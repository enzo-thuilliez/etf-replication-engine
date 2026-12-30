"""The agent over HTTP, for the dashboard's chat panel (ADR 0003).

`uv run python -m agent.server` or `make run-agent-api` serves:

- `POST /chat`: the conversation in, the agent's reply and the tool calls of the turn out;
- `GET /health`.

The service is stateless: the client sends the whole conversation (user and assistant text)
with every turn, and the server keeps nothing between requests. One `mcp-server` process is
started at startup and shared; turns run one at a time on it.
"""

from __future__ import annotations

import argparse
import asyncio
import ipaddress
import sys
from collections.abc import AsyncIterator, Sequence
from contextlib import asynccontextmanager
from typing import Literal

from fastapi import FastAPI, Request
from fastapi.responses import JSONResponse
from langchain_core.language_models import BaseChatModel
from langchain_core.messages import AIMessage, BaseMessage, HumanMessage, ToolMessage
from pydantic import BaseModel, Field, field_validator

from agent.config import ConfigError, load_config
from agent.core import build_agent, build_model
from agent.tools import engine_tools

DEFAULT_HOST = "127.0.0.1"
DEFAULT_PORT = 8090
MAX_MESSAGES = 100
"""A conversation longer than this is refused: the panel never needs more in one session."""


class ChatMessage(BaseModel):
    role: Literal["user", "assistant"]
    content: str = Field(min_length=1, max_length=8000)


class ChatRequest(BaseModel):
    messages: list[ChatMessage] = Field(min_length=1, max_length=MAX_MESSAGES)

    @field_validator("messages")
    @classmethod
    def ends_with_the_user(cls, messages: list[ChatMessage]) -> list[ChatMessage]:
        if messages[-1].role != "user":
            raise ValueError("the last message must be the user's")
        return messages


class ToolCallReport(BaseModel):
    name: str
    args: dict
    ok: bool
    error: str | None = None
    """The engine's error, as the tool returned it, when `ok` is false."""


class ChatResponse(BaseModel):
    reply: str
    tool_calls: list[ToolCallReport]


def to_langchain(messages: Sequence[ChatMessage]) -> list[BaseMessage]:
    return [
        HumanMessage(content=m.content) if m.role == "user" else AIMessage(content=m.content)
        for m in messages
    ]


def summarize_turn(new_messages: Sequence[BaseMessage]) -> ChatResponse:
    """The reply and the tool calls, in order, from the messages one agent turn added."""
    results = {m.tool_call_id: m for m in new_messages if isinstance(m, ToolMessage)}
    calls: list[ToolCallReport] = []
    reply = ""
    for message in new_messages:
        if not isinstance(message, AIMessage):
            continue
        for call in message.tool_calls:
            result = results.get(call["id"])
            failed = result is None or result.status == "error"
            calls.append(
                ToolCallReport(
                    name=call["name"],
                    args=call["args"],
                    ok=not failed,
                    error=(result.text if result is not None else "no result") if failed else None,
                )
            )
        if message.text:
            reply = message.text
    return ChatResponse(reply=reply, tool_calls=calls)


def create_app(model: BaseChatModel, command: Sequence[str]) -> FastAPI:
    """The chat service over `model`, with the engine's tools from `mcp-server` (`command`)."""
    state: dict = {}

    @asynccontextmanager
    async def lifespan(app: FastAPI) -> AsyncIterator[None]:
        async with engine_tools(command) as tools:
            state["agent"] = build_agent(model, tools)
            state["lock"] = asyncio.Lock()
            yield
        state.clear()

    app = FastAPI(title="ETF replication agent", lifespan=lifespan)

    @app.get("/health")
    async def health() -> dict:
        return {"status": "ok"}

    @app.post("/chat")
    async def chat(request: ChatRequest) -> ChatResponse:
        history = to_langchain(request.messages)
        async with state["lock"]:
            result = await state["agent"].ainvoke({"messages": history})
        return summarize_turn(result["messages"][len(history) :])

    @app.exception_handler(Exception)
    async def agent_failure(request: Request, error: Exception) -> JSONResponse:
        # The model or the MCP session failed (not an engine error: those come back as tool
        # results). Name the failure; never answer with numbers that did not come from a tool.
        return JSONResponse(
            status_code=502,
            content={"kind": "agent_error", "reason": f"{type(error).__name__}: {error}"},
        )

    return app


def parse_args(argv: Sequence[str]) -> argparse.Namespace:
    parser = argparse.ArgumentParser(prog="agent.server", description=__doc__.splitlines()[0])
    parser.add_argument("--host", default=DEFAULT_HOST, type=ipaddress.ip_address)
    parser.add_argument("--port", default=DEFAULT_PORT, type=int)
    return parser.parse_args(argv)


def main(argv: Sequence[str] | None = None) -> int:
    args = parse_args(sys.argv[1:] if argv is None else argv)
    try:
        config = load_config()
    except ConfigError as error:
        print(f"agent.server: {error}", file=sys.stderr)
        return 2
    import uvicorn

    app = create_app(build_model(config.azure), config.mcp_server_command)
    uvicorn.run(app, host=str(args.host), port=args.port)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
