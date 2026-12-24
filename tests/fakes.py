"""A scripted chat model for offline agent tests: no key, no network."""

from __future__ import annotations

from collections.abc import Iterable

from langchain_core.language_models.fake_chat_models import GenericFakeChatModel
from langchain_core.messages import AIMessage, ToolCall


class ScriptedModel(GenericFakeChatModel):
    """Replays `AIMessage`s in order. `create_agent` binds tools, which a script ignores."""

    def bind_tools(self, tools, **kwargs):
        return self


def scripted(*replies: AIMessage | str) -> ScriptedModel:
    return ScriptedModel(messages=iter(replies))


def call(name: str, args: dict, call_id: str) -> AIMessage:
    """An assistant turn that calls one tool."""
    return AIMessage(content="", tool_calls=[ToolCall(name=name, args=args, id=call_id)])


def calls(*tool_calls: tuple[str, dict, str]) -> AIMessage:
    """An assistant turn that calls several tools at once."""
    return AIMessage(
        content="",
        tool_calls=[ToolCall(name=n, args=a, id=i) for n, a, i in tool_calls],
    )


def all_tool_calls(messages: Iterable) -> list[ToolCall]:
    return [tc for m in messages if isinstance(m, AIMessage) for tc in m.tool_calls]
