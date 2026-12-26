"""Golden scenarios: what a correct agent does, as data (`eval/scenarios.json`).

A scenario lists the user's turns, the tool calls a correct agent makes (in order, with the
arguments the prompt specifies), the outcome the engine gives each call, and what the answer
must contain. Arguments may refer to an earlier call's result: the string `"$result[0].basket"`
stands for the `basket` field of the first expected call's result.
"""

from __future__ import annotations

import json
import re
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any

SCENARIOS_PATH = Path(__file__).resolve().parents[3] / "eval" / "scenarios.json"

TOOL_NAMES = ("optimize_basket", "compute_tracking_error", "simulate_rebalance")
"""The engine tools a scenario may expect."""

ERROR_KINDS = (
    "unknown_ticker",
    "unknown_index",
    "invalid_constraints",
    "invalid_basket",
    "infeasible",
    "solver_error",
)
"""The engine's `ToolError` kinds (docs/SPECS.md §2)."""

_REFERENCE = re.compile(r"^\$result\[(\d+)\]((?:\.\w+)*)$")


@dataclass(frozen=True)
class ExpectedCall:
    name: str
    args: dict[str, Any]
    outcome: str
    """`ok`, `infeasible` (a result with `feasible: false`) or `error:<kind>`."""


@dataclass(frozen=True)
class Scenario:
    id: str
    category: str
    turns: tuple[str, ...]
    tool_calls: tuple[ExpectedCall, ...]
    answer_must_include: tuple[str, ...] = ()
    clarify: bool = False
    note: str = ""
    raw: dict[str, Any] = field(default_factory=dict, repr=False, compare=False)


class ScenarioError(ValueError):
    """A scenario file that does not follow the format."""


def _check_outcome(outcome: str, where: str) -> None:
    if outcome in ("ok", "infeasible"):
        return
    kind = outcome.removeprefix("error:")
    if outcome.startswith("error:") and kind in ERROR_KINDS:
        return
    raise ScenarioError(f"{where}: unknown outcome {outcome!r}")


def parse(document: dict[str, Any]) -> list[Scenario]:
    """The scenarios of a parsed scenario file, checked."""
    scenarios: list[Scenario] = []
    seen: set[str] = set()
    for raw in document.get("scenarios", []):
        sid = raw.get("id")
        if not sid or sid in seen:
            raise ScenarioError(f"missing or duplicate scenario id: {sid!r}")
        seen.add(sid)
        turns = tuple(raw.get("turns", ()))
        if not turns or not all(isinstance(t, str) and t.strip() for t in turns):
            raise ScenarioError(f"{sid}: needs at least one non-empty turn")
        expected = raw.get("expected", {})
        calls = []
        for i, call in enumerate(expected.get("tool_calls", [])):
            where = f"{sid} call {i}"
            if call.get("name") not in TOOL_NAMES:
                raise ScenarioError(f"{where}: unknown tool {call.get('name')!r}")
            _check_outcome(call.get("outcome", "ok"), where)
            _check_references(call.get("args", {}), i, where)
            calls.append(
                ExpectedCall(call["name"], call.get("args", {}), call.get("outcome", "ok"))
            )
        clarify = bool(expected.get("clarify", False))
        if clarify and calls:
            raise ScenarioError(f"{sid}: a clarifying scenario expects no tool call")
        scenarios.append(
            Scenario(
                id=sid,
                category=raw.get("category", ""),
                turns=turns,
                tool_calls=tuple(calls),
                answer_must_include=tuple(expected.get("answer_must_include", ())),
                clarify=clarify,
                note=raw.get("note", ""),
                raw=raw,
            )
        )
    return scenarios


def load(path: Path = SCENARIOS_PATH) -> list[Scenario]:
    return parse(json.loads(path.read_text()))


def _check_references(value: Any, index: int, where: str) -> None:
    if isinstance(value, str) and value.startswith("$"):
        match = _REFERENCE.match(value)
        if not match or int(match.group(1)) >= index:
            raise ScenarioError(f"{where}: bad reference {value!r} (must name an earlier call)")
    elif isinstance(value, dict):
        for item in value.values():
            _check_references(item, index, where)
    elif isinstance(value, list):
        for item in value:
            _check_references(item, index, where)


def resolve(value: Any, results: list[Any]) -> Any:
    """`value` with every `$result[i].path` replaced by that path in `results[i]`."""
    if isinstance(value, str):
        match = _REFERENCE.match(value)
        if not match:
            return value
        target = results[int(match.group(1))]
        for key in filter(None, match.group(2).split(".")):
            target = target[key]
        return target
    if isinstance(value, dict):
        return {key: resolve(item, results) for key, item in value.items()}
    if isinstance(value, list):
        return [resolve(item, results) for item in value]
    return value


def outcome_of(result: dict[str, Any], is_error: bool) -> str:
    """The outcome label of one engine result, comparable with `ExpectedCall.outcome`."""
    if is_error:
        return f"error:{result.get('kind', '?')}"
    if result.get("feasible") is False:
        return "infeasible"
    return "ok"
