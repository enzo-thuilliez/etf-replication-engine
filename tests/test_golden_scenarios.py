"""The golden scenarios are well formed and agree with the real engine."""

from __future__ import annotations

import asyncio

import pytest

from agent.evals.scenarios import ScenarioError, load, outcome_of, parse, resolve
from agent.tools import engine_tools
from fakes import tool_json

SCENARIOS = load()


def test_the_file_covers_every_contract_category():
    categories = {s.category for s in SCENARIOS}
    assert {
        "tracking_error",
        "optimize",
        "rebalance",
        "chaining",
        "infeasible",
        "error",
        "clarify",
        "multi_turn",
        "out_of_scope",
    } <= categories
    assert 15 <= len(SCENARIOS) <= 25


def test_every_scenario_names_what_the_answer_must_show():
    for scenario in SCENARIOS:
        assert scenario.tool_calls or scenario.clarify or scenario.answer_must_include, scenario.id
        for call in scenario.tool_calls:
            if call.outcome != "ok":
                assert scenario.answer_must_include, f"{scenario.id}: a failure to surface"


@pytest.mark.parametrize(
    ("raw", "message"),
    [
        ({"id": "x", "turns": []}, "turn"),
        ({"id": "x", "turns": ["q"], "expected": {"tool_calls": [{"name": "beta"}]}}, "tool"),
        (
            {
                "id": "x",
                "turns": ["q"],
                "expected": {"tool_calls": [{"name": "optimize_basket", "outcome": "boom"}]},
            },
            "outcome",
        ),
        (
            {
                "id": "x",
                "turns": ["q"],
                "expected": {
                    "tool_calls": [
                        {"name": "compute_tracking_error", "args": {"basket": "$result[0].basket"}}
                    ]
                },
            },
            "reference",
        ),
        (
            {
                "id": "x",
                "turns": ["q"],
                "expected": {"clarify": True, "tool_calls": [{"name": "optimize_basket"}]},
            },
            "clarifying",
        ),
    ],
)
def test_malformed_scenarios_are_rejected(raw, message):
    with pytest.raises(ScenarioError, match=message):
        parse({"scenarios": [raw]})


def test_references_resolve_into_earlier_results():
    results = [{"basket": {"positions": [{"ticker": "AAPL", "weight": 1.0}]}}]
    args = {"index_id": "i", "basket": "$result[0].basket", "n": [1, "$x"]}
    assert resolve(args, results) == {
        "index_id": "i",
        "basket": {"positions": [{"ticker": "AAPL", "weight": 1.0}]},
        "n": [1, "$x"],
    }


def _replay(command, scenario):
    """Runs the scenario's expected calls on the engine; returns (outcome, result) per call."""

    async def run():
        async with engine_tools(command) as tools:
            by_name = {tool.name: tool for tool in tools}
            results, observed = [], []
            for i, call in enumerate(scenario.tool_calls):
                message = await by_name[call.name].ainvoke(
                    {
                        "args": resolve(call.args, results),
                        "id": f"{scenario.id}-{i}",
                        "name": call.name,
                        "type": "tool_call",
                    }
                )
                result = tool_json(message)
                results.append(result)
                observed.append((outcome_of(result, message.status == "error"), result))
            return observed

    return asyncio.run(run())


@pytest.mark.parametrize("scenario", [s for s in SCENARIOS if s.tool_calls], ids=lambda s: s.id)
def test_expected_calls_behave_as_the_scenario_says(mcp_server_command, scenario):
    observed = _replay(mcp_server_command, scenario)
    assert [outcome for outcome, _ in observed] == [c.outcome for c in scenario.tool_calls]
    # What the answer must quote is in what the engine returned (an error, a reason).
    failures = " ".join(str(r) for o, r in observed if o != "ok")
    for text in scenario.answer_must_include if failures else ():
        assert text in failures, f"{scenario.id}: {text!r} not in {failures}"
