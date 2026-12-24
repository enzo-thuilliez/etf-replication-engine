"""The engine's tools, from `mcp-server` over MCP (stdio).

The agent never computes a number itself (AGENTS.md principle 1): every figure comes from one
of these tools, served by the Rust engine.
"""

from __future__ import annotations

from collections.abc import AsyncIterator, Sequence
from contextlib import asynccontextmanager

from langchain_core.tools import BaseTool
from langchain_mcp_adapters.client import MultiServerMCPClient
from langchain_mcp_adapters.tools import load_mcp_tools

SERVER_NAME = "engine"

ENGINE_TOOLS = ("optimize_basket", "compute_tracking_error", "simulate_rebalance")
"""The tools of the AGENTS.md contract, as `mcp-server` names them."""


class MissingToolsError(RuntimeError):
    """The MCP server does not serve every tool of the contract."""


def connections(command: Sequence[str]) -> dict:
    """The `MultiServerMCPClient` connection for `mcp-server` started with `command`."""
    if not command:
        raise ValueError("the MCP server command is empty")
    return {
        SERVER_NAME: {
            "transport": "stdio",
            "command": command[0],
            "args": list(command[1:]),
        }
    }


@asynccontextmanager
async def engine_tools(command: Sequence[str]) -> AsyncIterator[list[BaseTool]]:
    """Starts `mcp-server` once and yields its tools as LangChain tools.

    The session stays open for the whole block, so every tool call reuses the same server
    process. An engine error (infeasible constraints, unknown ticker...) comes back to the
    model as an error `ToolMessage` carrying the engine's structured error, not as an exception.

    Raises:
        MissingToolsError: if the server lacks one of `ENGINE_TOOLS`.
    """
    client = MultiServerMCPClient(connections(command))
    async with client.session(SERVER_NAME) as session:
        tools = await load_mcp_tools(session)
        served = {tool.name for tool in tools}
        missing = [name for name in ENGINE_TOOLS if name not in served]
        if missing:
            raise MissingToolsError(
                f"mcp-server does not serve {', '.join(missing)} (served: {sorted(served)})"
            )
        yield [tool for tool in tools if tool.name in ENGINE_TOOLS]
