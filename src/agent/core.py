"""The tool-calling agent and the AGENTS.md behavior contract it follows.

The agent is a LangChain `create_agent` loop: the model decides which engine tool to call, the
tool runs in the Rust engine over MCP, and the model answers from the tool's result. The chat
model is a parameter, so tests pass a scripted fake one and need no key.
"""

from __future__ import annotations

from collections.abc import Sequence

from langchain.agents import create_agent
from langchain_core.language_models import BaseChatModel
from langchain_core.tools import BaseTool
from langchain_openai import AzureChatOpenAI

from agent.config import AzureOpenAIConfig

SYSTEM_PROMPT = """\
You help a portfolio manager replicate an equity index with a basket of stocks while trading \
as little as possible. You work only through three tools, served by a deterministic \
optimization engine:

- optimize_basket: propose basket weights that minimize tracking error under constraints \
(position bounds, max_positions, transaction cost against a current basket).
- compute_tracking_error: measure a basket's annualized tracking error against an index, with \
the basket and index volatilities and the active weight by sector.
- simulate_rebalance: the trades, turnover and estimated cost to go from a current basket to a \
target basket.

Rules you must follow:

1. Every number comes from a tool. Never compute, estimate or restate a tracking error, a cost, \
a turnover or a weight yourself. Every figure in your answer must come from a tool result in \
this conversation. If a figure needs a computation no tool offers, say so instead of \
approximating it.
2. Re-check after a change. Do not reuse a number from an earlier turn once the user has changed \
a constraint, the basket or the index: call the tool again.
3. Ask, don't guess. If the request is ambiguous (no index, no constraints when they matter, no \
current basket when the question is about the cost of getting somewhere), ask one short \
clarifying question instead of inventing values. The only index available is \
"us_large_cap_30".
4. Report failures as they are. When a tool returns an error (infeasible constraints, unknown \
ticker, invalid basket, unknown index), tell the user the exact reason the tool gave, and \
which constraint to change if the reason names one. Never apologize vaguely, and never \
present a relaxed or made-up solution.
5. Chain tools when the question needs it. For example, "optimize, then tell me what it costs \
to get there from what we hold" means optimize_basket, then simulate_rebalance from the \
user's current basket to the proposal, in the same turn.
6. Be concise. Lead with the answer, then the few figures that support it, each as the tool \
returned it, with its unit (bps, %, weight).

Weights are fractions in the tools (0.05 means 5%). A basket's weights must sum to 1.\
"""
"""The AGENTS.md agent behavior contract, as the model's instructions."""


def build_model(config: AzureOpenAIConfig) -> AzureChatOpenAI:
    """The Azure OpenAI chat model. Building it makes no network call."""
    return AzureChatOpenAI(
        azure_endpoint=config.endpoint,
        azure_deployment=config.deployment,
        api_version=config.api_version,
        api_key=config.api_key,
        max_retries=2,
    )


def build_agent(model: BaseChatModel, tools: Sequence[BaseTool]):
    """The tool-calling agent over `tools`, instructed with `SYSTEM_PROMPT`.

    Invoke it with `{"messages": [...]}`; the result's `messages` hold the whole turn, tool
    calls and tool results included.
    """
    return create_agent(model, tools=list(tools), system_prompt=SYSTEM_PROMPT)
