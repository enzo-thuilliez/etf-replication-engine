"""Fake chat models for offline agent tests: no key, no network."""

from __future__ import annotations

import json
from collections.abc import Callable, Iterable, Sequence
from typing import Any

from langchain_core.callbacks import CallbackManagerForLLMRun
from langchain_core.language_models import BaseChatModel
from langchain_core.language_models.fake_chat_models import GenericFakeChatModel
from langchain_core.messages import AIMessage, BaseMessage, ToolCall, ToolMessage
from langchain_core.outputs import ChatGeneration, ChatResult


class ScriptedModel(GenericFakeChatModel):
    """Replays `AIMessage`s in order. `create_agent` binds tools, which a script ignores."""

    def bind_tools(self, tools, **kwargs):
        return self


def scripted(*replies: AIMessage | str) -> ScriptedModel:
    return ScriptedModel(messages=iter(replies))


Policy = Callable[[Sequence[BaseMessage]], AIMessage]


class PolicyModel(BaseChatModel):
    """A model whose next turn is computed from the conversation so far.

    Lets a test chain tools on real results, e.g. call `simulate_rebalance` with the basket the
    engine just proposed, without an LLM.
    """

    policy: Policy

    @property
    def _llm_type(self) -> str:
        return "policy-fake"

    def bind_tools(self, tools, **kwargs):
        return self

    def _generate(
        self,
        messages: list[BaseMessage],
        stop: list[str] | None = None,
        run_manager: CallbackManagerForLLMRun | None = None,
        **kwargs: Any,
    ) -> ChatResult:
        return ChatResult(generations=[ChatGeneration(message=self.policy(messages))])


def call(name: str, args: dict, call_id: str) -> AIMessage:
    """An assistant turn that calls one tool."""
    return AIMessage(content="", tool_calls=[ToolCall(name=name, args=args, id=call_id)])


def all_tool_calls(messages: Iterable) -> list[ToolCall]:
    return [tc for m in messages if isinstance(m, AIMessage) for tc in m.tool_calls]


def tool_messages(messages: Iterable) -> list[ToolMessage]:
    return [m for m in messages if isinstance(m, ToolMessage)]


def tool_json(message: ToolMessage | Any) -> dict:
    """The JSON a tool returned, whether its content is a string or content blocks."""
    content = message.content if isinstance(message, ToolMessage) else message
    if isinstance(content, str):
        return json.loads(content)
    texts = [block["text"] for block in content if block.get("type") == "text"]
    return json.loads(texts[0])
