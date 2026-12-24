from langchain_core.messages import AIMessage, HumanMessage, ToolMessage
from langchain_core.tools import tool

from agent.config import AzureOpenAIConfig
from agent.core import SYSTEM_PROMPT, build_agent, build_model
from fakes import all_tool_calls, call, scripted


def test_the_prompt_carries_the_behavior_contract():
    prompt = SYSTEM_PROMPT.lower()
    for tool_name in ("optimize_basket", "compute_tracking_error", "simulate_rebalance"):
        assert tool_name in prompt
    assert "every number comes from a tool" in prompt
    assert "clarifying question" in prompt
    assert "exact reason the tool gave" in prompt
    assert "optimize_basket, then simulate_rebalance" in prompt
    assert "us_large_cap_30" in prompt


def test_building_the_azure_model_makes_no_call():
    model = build_model(
        AzureOpenAIConfig(
            endpoint="https://example.openai.azure.com/",
            api_key="test-key",
            deployment="gpt-test",
            api_version="2026-01-01",
        )
    )
    assert model.deployment_name == "gpt-test"
    assert model.openai_api_version == "2026-01-01"


@tool
def compute_tracking_error(index_id: str, basket: dict) -> str:
    """Stand-in for the engine tool."""
    return '{"tracking_error_bps": 123.4}'


def test_the_agent_sends_the_system_prompt_and_runs_the_tool_loop():
    model = scripted(
        call(
            "compute_tracking_error",
            {"index_id": "us_large_cap_30", "basket": {"positions": []}},
            "call-1",
        ),
        AIMessage(content="The tracking error is 123.4 bps."),
    )
    agent = build_agent(model, [compute_tracking_error])

    result = agent.invoke({"messages": [HumanMessage(content="TE of my basket?")]})

    messages = result["messages"]
    assert [tc["name"] for tc in all_tool_calls(messages)] == ["compute_tracking_error"]
    tool_messages = [m for m in messages if isinstance(m, ToolMessage)]
    assert tool_messages[0].content == '{"tracking_error_bps": 123.4}'
    assert messages[-1].content == "The tracking error is 123.4 bps."
