"""A terminal chat with the agent: `uv run python -m agent` or `make run-agent`."""

from __future__ import annotations

import asyncio
import json
import sys
from collections.abc import Callable
from typing import TextIO

from langchain_core.language_models import BaseChatModel
from langchain_core.messages import AIMessage, BaseMessage, HumanMessage, ToolMessage

from agent.config import ConfigError, load_config
from agent.core import build_agent, build_model
from agent.tools import engine_tools

PROMPT = "you> "
BANNER = (
    "ETF replication agent. Ask about the us_large_cap_30 index; "
    "every figure comes from the engine. Ctrl-D to quit."
)


def describe(message: BaseMessage) -> list[str]:
    """The lines to show for one message of the agent's turn, as it happens."""
    if isinstance(message, AIMessage):
        lines = [
            f"  -> {call['name']}({json.dumps(call['args'], separators=(',', ':'))})"
            for call in message.tool_calls
        ]
        if message.text:
            lines.append(f"agent> {message.text}")
        return lines
    if isinstance(message, ToolMessage):
        status = "error" if message.status == "error" else "ok"
        return [f"  <- {message.name}: {status}"]
    return []


async def repl(
    agent,
    read: Callable[[str], str] = input,
    out: TextIO = sys.stdout,
) -> list[BaseMessage]:
    """Chats until end of input; keeps the history across turns and returns it."""
    history: list[BaseMessage] = []
    print(BANNER, file=out, flush=True)
    while True:
        try:
            line = await asyncio.to_thread(read, PROMPT)
        except (EOFError, KeyboardInterrupt):
            print(file=out, flush=True)
            return history
        if not line.strip():
            continue
        history.append(HumanMessage(content=line))
        async for update in agent.astream({"messages": history}, stream_mode="updates"):
            for node_output in update.values():
                for message in (node_output or {}).get("messages", []):
                    history.append(message)
                    for text in describe(message):
                        print(text, file=out, flush=True)


async def chat(model: BaseChatModel, command, read=input, out: TextIO = sys.stdout):
    """Starts `mcp-server`, builds the agent over its tools and runs the REPL."""
    async with engine_tools(command) as tools:
        return await repl(build_agent(model, tools), read, out)


def main() -> int:
    try:
        config = load_config()
    except ConfigError as error:
        print(f"agent: {error}", file=sys.stderr)
        return 2
    asyncio.run(chat(build_model(config.azure), config.mcp_server_command))
    return 0
