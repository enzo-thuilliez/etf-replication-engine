"""Agent scenarios against the real engine (mcp-server over stdio), with a fake model.

The fake model stands in for the LLM's decisions; everything else is real: the agent loop, the
MCP client, `mcp-server` and the Rust engine. These check the plumbing the AGENTS.md behavior
contract relies on: chaining, errors reported as returned, numbers taken from the tools.
"""

from __future__ import annotations

import asyncio

from langchain_core.messages import AIMessage, HumanMessage

from agent.core import build_agent
from agent.tools import engine_tools
from fakes import PolicyModel, all_tool_calls, call, tool_json, tool_messages

INDEX = "us_large_cap_30"
CURRENT = {
    "positions": [
        {"ticker": "AAPL", "weight": 0.5},
        {"ticker": "MSFT", "weight": 0.3},
        {"ticker": "XOM", "weight": 0.2},
    ]
}
CONSTRAINTS = {"max_weight": 0.1, "max_positions": 12, "transaction_cost_bps": 10.0}


def run_agent(command, policy, prompt: str):
    async def run():
        async with engine_tools(command) as tools:
            agent = build_agent(PolicyModel(policy=policy), tools)
            result = await agent.ainvoke({"messages": [HumanMessage(content=prompt)]})
            return result["messages"]

    return asyncio.run(run())


def last_tool_result(messages):
    tools = tool_messages(messages)
    return tools[-1] if tools else None


def test_optimize_then_rebalance_in_one_turn(mcp_server_command):
    """'Optimize, then what does it cost from what we hold' chains the two tools."""

    def policy(messages):
        last = last_tool_result(messages)
        if last is None:
            return call(
                "optimize_basket",
                {"index_id": INDEX, "constraints": CONSTRAINTS, "current_basket": CURRENT},
                "opt-1",
            )
        if last.name == "optimize_basket":
            proposal = tool_json(last)
            return call(
                "simulate_rebalance",
                {
                    "current_basket": CURRENT,
                    "target_basket": proposal["basket"],
                    "constraints": CONSTRAINTS,
                },
                "reb-1",
            )
        rebalance = tool_json(last)
        return AIMessage(
            content=f"Turnover {rebalance['turnover']:.4f}, cost {rebalance['total_cost_bps']} bps."
        )

    messages = run_agent(mcp_server_command, policy, "Optimize, then cost it from my basket.")

    assert [tc["name"] for tc in all_tool_calls(messages)] == [
        "optimize_basket",
        "simulate_rebalance",
    ]
    proposal, rebalance = (tool_json(m) for m in tool_messages(messages))
    assert proposal["feasible"] is True
    assert len(proposal["basket"]["positions"]) <= 12
    assert proposal["expected_tracking_error_bps"] > 0
    assert rebalance["trades"], "moving from 3 names to the proposal needs trades"
    # The engine's figures, not the model's, end up in the answer.
    assert f"{rebalance['turnover']:.4f}" in messages[-1].content
    assert str(rebalance["total_cost_bps"]) in messages[-1].content


def test_infeasible_constraints_come_back_with_the_engine_reason(mcp_server_command):
    def policy(messages):
        last = last_tool_result(messages)
        if last is None:
            return call(
                "optimize_basket",
                {"index_id": INDEX, "constraints": {"max_weight": 0.01, "max_positions": 12}},
                "opt-1",
            )
        return AIMessage(content=f"Not possible: {tool_json(last)['infeasible_reason']}")

    messages = run_agent(mcp_server_command, policy, "Optimize with 1% max weight.")

    result = tool_json(tool_messages(messages)[0])
    assert result["feasible"] is False
    assert result["basket"] is None
    assert "max_weight" in result["infeasible_reason"]
    assert result["infeasible_reason"] in messages[-1].content


def test_an_unknown_ticker_is_an_error_the_model_sees(mcp_server_command):
    def policy(messages):
        last = last_tool_result(messages)
        if last is None:
            return call(
                "simulate_rebalance",
                {
                    "current_basket": {"positions": [{"ticker": "ZZZZ", "weight": 1.0}]},
                    "target_basket": CURRENT,
                    "constraints": {},
                },
                "reb-1",
            )
        return AIMessage(content=f"The engine refused: {tool_json(last)}")

    messages = run_agent(mcp_server_command, policy, "Rebalance from ZZZZ.")

    error = tool_messages(messages)[0]
    assert error.status == "error"
    assert tool_json(error) == {"kind": "unknown_ticker", "ticker": "ZZZZ"}
    assert "unknown_ticker" in messages[-1].content


def test_tool_results_are_the_engine_numbers(mcp_server_command):
    """What the agent sees equals a direct call to the engine: nothing is rewritten on the way."""
    args = {"index_id": INDEX, "basket": CURRENT, "lookback_days": 60}

    def policy(messages):
        if last_tool_result(messages) is None:
            return call("compute_tracking_error", args, "te-1")
        return AIMessage(content="done")

    messages = run_agent(mcp_server_command, policy, "TE over 60 days?")

    async def direct():
        async with engine_tools(mcp_server_command) as tools:
            te = next(t for t in tools if t.name == "compute_tracking_error")
            return tool_json(await te.ainvoke(args))

    assert tool_json(tool_messages(messages)[0]) == asyncio.run(direct())
