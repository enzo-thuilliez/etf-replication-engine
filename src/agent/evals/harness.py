"""Deterministic scoring of an agent run against a golden scenario.

No LLM judge: every metric is a check on what the agent did (its tool calls) and on its answer
text, against the scenario and the engine's own results.

- `tool_correctness`: the agent called exactly the expected tools, in order.
- `argument_match`: share of expected calls whose arguments appear in the actual call (extra
  arguments allowed; `$result[i]` references resolved against the agent's own results).
- `grounded_numbers`: share of the numbers in the answers found in a tool result of that
  conversation or in the user's own words (AGENTS.md principle 1).
- `error_surfaced`: every `answer_must_include` text is in the answers.
- `clarification`: for an ambiguous request, a question and no tool call.

A metric that does not apply to a scenario is `None`; a scenario passes when every applicable
metric is 1.
"""

from __future__ import annotations

import json
import math
import re
from collections.abc import Callable, Iterable, Sequence
from dataclasses import asdict, dataclass, field
from typing import Any

from langchain_core.language_models import BaseChatModel
from langchain_core.messages import AIMessage, BaseMessage, HumanMessage, ToolMessage
from langchain_core.tools import BaseTool

from agent.core import build_agent
from agent.evals.scenarios import Scenario, resolve

TOLERANCE = 1e-9

_NUMBER = re.compile(r"(?<![\w.])-?\d+(?:\.\d+)?")
_LIST_MARKER = re.compile(r"^\s*\d+[.)]\s", re.MULTILINE)


@dataclass
class ToolCallRecord:
    name: str
    args: dict[str, Any]
    result: Any
    is_error: bool


@dataclass
class RunRecord:
    """What the agent did on one scenario: its calls with their results, and its answers."""

    scenario_id: str
    calls: list[ToolCallRecord] = field(default_factory=list)
    answers: list[str] = field(default_factory=list)


@dataclass
class ScenarioScore:
    scenario_id: str
    category: str
    tool_correctness: float | None
    argument_match: float | None
    grounded_numbers: float | None
    error_surfaced: float | None
    clarification: float | None
    ungrounded: list[str] = field(default_factory=list)
    called: list[str] = field(default_factory=list)

    METRICS = (
        "tool_correctness",
        "argument_match",
        "grounded_numbers",
        "error_surfaced",
        "clarification",
    )

    @property
    def passed(self) -> bool:
        values = [getattr(self, m) for m in self.METRICS]
        return all(v == 1.0 for v in values if v is not None)


# --- recording a run -------------------------------------------------------------------------


def _parse_tool_content(content: Any) -> Any:
    if isinstance(content, list):
        texts = [
            b.get("text", "") for b in content if isinstance(b, dict) and b.get("type") == "text"
        ]
        content = texts[0] if texts else ""
    try:
        return json.loads(content)
    except (TypeError, ValueError):
        return content


def record(scenario_id: str, turns: Sequence[Sequence[BaseMessage]]) -> RunRecord:
    """A `RunRecord` from the messages each turn added (tool calls, results, answer)."""
    run = RunRecord(scenario_id)
    for messages in turns:
        pending: dict[str, tuple[str, dict]] = {}
        answer = ""
        for message in messages:
            if isinstance(message, AIMessage):
                for call in message.tool_calls:
                    pending[call["id"]] = (call["name"], call["args"])
                if message.text:
                    answer = message.text
            elif isinstance(message, ToolMessage):
                name, args = pending.pop(message.tool_call_id, (message.name or "?", {}))
                run.calls.append(
                    ToolCallRecord(
                        name,
                        args,
                        _parse_tool_content(message.content),
                        message.status == "error",
                    )
                )
        run.answers.append(answer)
    return run


async def run_scenario(
    model: BaseChatModel, tools: Sequence[BaseTool], scenario: Scenario
) -> RunRecord:
    """Plays the scenario's turns through the agent, keeping the history, and records the run."""
    agent = build_agent(model, tools)
    history: list[BaseMessage] = []
    turns: list[list[BaseMessage]] = []
    for text in scenario.turns:
        history.append(HumanMessage(content=text))
        before = len(history)
        result = await agent.ainvoke({"messages": history})
        history = list(result["messages"])
        turns.append(history[before:])
    return record(scenario.id, turns)


async def run_all(
    model_for: Callable[[Scenario], BaseChatModel],
    tools: Sequence[BaseTool],
    scenarios: Iterable[Scenario],
) -> list[tuple[RunRecord, ScenarioScore]]:
    """Runs and scores every scenario; `model_for` gives the model to use for each one."""
    out = []
    for scenario in scenarios:
        run = await run_scenario(model_for(scenario), tools, scenario)
        out.append((run, score(scenario, run)))
    return out


# --- metrics ---------------------------------------------------------------------------------


def is_subset(expected: Any, actual: Any) -> bool:
    """`expected` is contained in `actual` (dict keys may be extra; numbers compared loosely)."""
    if isinstance(expected, dict):
        return isinstance(actual, dict) and all(
            key in actual and is_subset(value, actual[key]) for key, value in expected.items()
        )
    if isinstance(expected, list):
        return (
            isinstance(actual, list)
            and len(expected) == len(actual)
            and all(is_subset(e, a) for e, a in zip(expected, actual, strict=True))
        )
    if isinstance(expected, bool) or isinstance(actual, bool):
        return type(expected) is type(actual) and expected == actual
    if isinstance(expected, int | float) and isinstance(actual, int | float):
        return math.isclose(expected, actual, rel_tol=1e-9, abs_tol=TOLERANCE)
    return expected == actual


def numbers_in_text(text: str) -> list[str]:
    """The numbers written in `text`, minus list markers ("1. ") and digits inside names."""
    return _NUMBER.findall(_LIST_MARKER.sub(" ", text))


def _numbers_in_value(value: Any) -> Iterable[float]:
    if isinstance(value, bool):
        return
    if isinstance(value, int | float):
        yield float(value)
    elif isinstance(value, str):
        yield from (float(n) for n in _NUMBER.findall(value))
    elif isinstance(value, dict):
        yield len(value)
        for item in value.values():
            yield from _numbers_in_value(item)
    elif isinstance(value, list):
        yield len(value)
        for item in value:
            yield from _numbers_in_value(item)


def grounding_candidates(run: RunRecord, turns: Sequence[str]) -> set[float]:
    """Numbers the answers may state: from the tool results (also as percentages) and the
    user's turns."""
    found: set[float] = set()
    for call in run.calls:
        for number in _numbers_in_value(call.result):
            found.update((number, number * 100))
    for text in turns:
        found.update(float(n) for n in numbers_in_text(text))
    return found


def is_grounded(written: str, candidates: set[float]) -> bool:
    """`written` (as printed, e.g. "365.6") matches a candidate rounded to its decimals."""
    decimals = len(written.split(".")[1]) if "." in written else 0
    value = float(written)
    half_step = 0.5 * 10**-decimals + TOLERANCE
    return any(abs(abs(c) - abs(value)) <= half_step for c in candidates)


def score(scenario: Scenario, run: RunRecord) -> ScenarioScore:
    called = [c.name for c in run.calls]
    expected = [c.name for c in scenario.tool_calls]
    answers = "\n".join(run.answers)

    tool_correctness = None if scenario.clarify else float(called == expected)

    argument_match = None
    if scenario.tool_calls:
        results = [c.result for c in run.calls]
        matched = 0
        for i, call in enumerate(scenario.tool_calls):
            if i >= len(run.calls) or run.calls[i].name != call.name:
                continue
            try:
                wanted = resolve(call.args, results)
            except (IndexError, KeyError, TypeError):
                continue
            matched += is_subset(wanted, run.calls[i].args)
        argument_match = matched / len(scenario.tool_calls)

    written = numbers_in_text(answers)
    candidates = grounding_candidates(run, scenario.turns)
    ungrounded = [n for n in written if not is_grounded(n, candidates)]
    grounded_numbers = None if not written else 1 - len(ungrounded) / len(written)

    error_surfaced = None
    if scenario.answer_must_include:
        lower = answers.lower()
        error_surfaced = float(all(t.lower() in lower for t in scenario.answer_must_include))

    clarification = None
    if scenario.clarify:
        clarification = float(not run.calls and "?" in answers)

    return ScenarioScore(
        scenario_id=scenario.id,
        category=scenario.category,
        tool_correctness=tool_correctness,
        argument_match=argument_match,
        grounded_numbers=grounded_numbers,
        error_surfaced=error_surfaced,
        clarification=clarification,
        ungrounded=ungrounded,
        called=called,
    )


# --- report ----------------------------------------------------------------------------------


def summarize(scores: Sequence[ScenarioScore]) -> dict[str, Any]:
    """Per-metric means over the scenarios where each applies, and the pass rate."""
    summary: dict[str, Any] = {
        "scenarios": len(scores),
        "passed": sum(s.passed for s in scores),
    }
    for metric in ScenarioScore.METRICS:
        values = [getattr(s, metric) for s in scores if getattr(s, metric) is not None]
        summary[metric] = round(sum(values) / len(values), 4) if values else None
    return summary


def report_json(scores: Sequence[ScenarioScore]) -> str:
    rows = [{**asdict(s), "passed": s.passed} for s in scores]
    return json.dumps({"summary": summarize(scores), "scenarios": rows}, indent=2) + "\n"


def report_markdown(scores: Sequence[ScenarioScore]) -> str:
    def cell(value: float | None) -> str:
        return "–" if value is None else f"{value:.2f}"

    header = ["scenario", "pass", *ScenarioScore.METRICS]
    lines = ["| " + " | ".join(header) + " |", "|" + " --- |" * len(header)]
    for s in scores:
        values = [cell(getattr(s, m)) for m in ScenarioScore.METRICS]
        lines.append(
            f"| {s.scenario_id} | {'yes' if s.passed else 'no'} | " + " | ".join(values) + " |"
        )
    summary = summarize(scores)
    totals = [cell(summary[m]) for m in ScenarioScore.METRICS]
    lines.append(
        f"| **all** | {summary['passed']}/{summary['scenarios']} | " + " | ".join(totals) + " |"
    )
    return "\n".join(lines) + "\n"
