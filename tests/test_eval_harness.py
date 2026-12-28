"""The eval harness gives a correct agent full marks and catches each kind of failure."""

from __future__ import annotations

import asyncio
import json

import pytest
from langchain_core.messages import AIMessage, HumanMessage, ToolMessage

from agent.evals.harness import (
    ScenarioScore,
    is_grounded,
    is_subset,
    numbers_in_text,
    report_json,
    report_markdown,
    run_all,
    summarize,
)
from agent.evals.scenarios import load, resolve
from agent.tools import engine_tools
from fakes import PolicyModel, tool_json

SCENARIOS = {s.id: s for s in load()}


def _results(messages):
    return [tool_json(m) for m in messages if isinstance(m, ToolMessage)]


def oracle(scenario, answer=None, tamper=None):
    """A model that does exactly what the scenario expects, then quotes the engine.

    On a multi-turn scenario it makes one expected call per turn and the rest on the last one.
    `answer(results)` overrides the final text; `tamper(i, args)` alters the i-th call.
    """
    calls = list(scenario.tool_calls)

    def policy(messages):
        humans = [m for m in messages if isinstance(m, HumanMessage)]
        turn = len(humans) - 1
        done = sum(isinstance(m, ToolMessage) for m in messages)
        last_turn = turn == len(scenario.turns) - 1
        quota = len(calls) if last_turn else min(turn + 1, len(calls))
        if done < quota:
            call = calls[done]
            args = resolve(call.args, _results(messages))
            if tamper:
                name, args = tamper(done, call.name, args)
            else:
                name = call.name
            return AIMessage(
                content="",
                tool_calls=[{"name": name, "args": args, "id": f"c{done}", "type": "tool_call"}],
            )
        results = _results(messages)
        if answer is not None:
            return AIMessage(content=answer(results))
        if scenario.clarify:
            return AIMessage(content="Which constraints and which current basket should I use?")
        if not calls:
            return AIMessage(content="No tool computes that, so I cannot give a figure.")
        return AIMessage(content="The engine returned: " + json.dumps(results[-1]))

    return PolicyModel(policy=policy)


def evaluate(command, pairs):
    """Runs (scenario, model) pairs on the real engine and returns the scores."""

    async def run():
        async with engine_tools(command) as tools:
            models = iter([m for _, m in pairs])  # run_all asks for them in order
            return await run_all(lambda s: next(models), tools, [s for s, _ in pairs])

    return [score for _, score in asyncio.run(run())]


def test_a_correct_agent_passes_every_golden_scenario(mcp_server_command):
    scores = evaluate(mcp_server_command, [(s, oracle(s)) for s in SCENARIOS.values()])
    failed = {s.scenario_id: s for s in scores if not s.passed}
    assert not failed, failed
    summary = summarize(scores)
    assert summary["passed"] == len(SCENARIOS)
    assert summary["tool_correctness"] == 1.0
    assert summary["grounded_numbers"] == 1.0


def test_each_kind_of_failure_is_caught(mcp_server_command):
    te = SCENARIOS["te-basic"]
    chain = SCENARIOS["chain-optimize-rebalance"]
    infeasible = SCENARIOS["infeasible-max-weight"]
    clarify = SCENARIOS["ambiguous-rebalance"]

    def wrong_tool(i, name, args):
        return "optimize_basket", {"index_id": "us_large_cap_30"}

    def wrong_args(i, name, args):
        return name, {**args, "constraints": {"transaction_cost_bps": 50}} if i == 1 else args

    pairs = [
        (te, oracle(te, tamper=wrong_tool)),
        (chain, oracle(chain, tamper=wrong_args)),
        (te, oracle(te, answer=lambda r: "The tracking error is about 123.4 bps.")),
        (infeasible, oracle(infeasible, answer=lambda r: "That did not work, sorry.")),
        (clarify, oracle(clarify, answer=lambda r: "Done, the fund is rebalanced.")),
    ]
    wrong, args, invented, hidden, no_question = evaluate(mcp_server_command, pairs)

    assert wrong.tool_correctness == 0.0 and not wrong.passed
    assert args.tool_correctness == 1.0 and args.argument_match == 0.5
    assert invented.grounded_numbers == 0.0 and invented.ungrounded == ["123.4"]
    assert hidden.error_surfaced == 0.0
    assert no_question.clarification == 0.0
    assert not any(s.passed for s in (args, invented, hidden, no_question))


def test_the_reports_carry_every_score():
    scores = [
        ScenarioScore("a", "x", 1.0, 1.0, 1.0, None, None),
        ScenarioScore("b", "y", 0.0, 0.5, None, 1.0, None, ungrounded=["9.9"]),
    ]
    data = json.loads(report_json(scores))
    assert data["summary"] == {
        "scenarios": 2,
        "passed": 1,
        "tool_correctness": 0.5,
        "argument_match": 0.75,
        "grounded_numbers": 1.0,
        "error_surfaced": 1.0,
        "clarification": None,
    }
    assert data["scenarios"][1]["ungrounded"] == ["9.9"]
    markdown = report_markdown(scores)
    assert "| a | yes | 1.00 | 1.00 | 1.00 | – | – |" in markdown
    assert "| **all** | 1/2 |" in markdown


@pytest.mark.parametrize(
    ("written", "grounded"),
    [("365.6", True), ("365.55", True), ("366", True), ("365.7", False), ("12.0", False)],
)
def test_a_number_is_grounded_when_it_rounds_to_a_tool_figure(written, grounded):
    assert is_grounded(written, {365.554}) is grounded


def test_numbers_skip_list_markers_and_names():
    text = "1. TE on us_large_cap_30 is 365.6 bps\n2. Turnover 70%, cost -7.0 bps"
    assert numbers_in_text(text) == ["365.6", "70", "-7.0"]


def test_subset_allows_extra_keys_and_loose_numbers():
    assert is_subset({"a": 1, "b": {"c": 0.1}}, {"a": 1.0, "b": {"c": 0.1 + 1e-12, "d": 2}, "e": 3})
    assert not is_subset({"a": [1]}, {"a": [1, 2]})
    assert not is_subset({"a": True}, {"a": 1})
