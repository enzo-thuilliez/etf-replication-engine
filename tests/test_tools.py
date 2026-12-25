import asyncio
import json

import pytest

from agent.tools import ENGINE_TOOLS, connections, engine_tools


def test_connection_starts_the_server_over_stdio():
    assert connections(["./mcp-server", "--x"]) == {
        "engine": {"transport": "stdio", "command": "./mcp-server", "args": ["--x"]}
    }
    with pytest.raises(ValueError):
        connections([])


def _structured(content):
    """The tool result's JSON, whether it comes as a string or as content blocks."""
    if isinstance(content, str):
        return json.loads(content)
    texts = [block["text"] for block in content if block.get("type") == "text"]
    return json.loads(texts[0])


def test_loads_the_three_engine_tools_with_their_schemas(mcp_server_command):
    async def run():
        async with engine_tools(mcp_server_command) as tools:
            return {tool.name: tool for tool in tools}

    tools = asyncio.run(run())
    assert set(tools) == set(ENGINE_TOOLS)
    schema = tools["optimize_basket"].args_schema
    properties = schema["properties"] if isinstance(schema, dict) else schema.model_json_schema()
    assert "index_id" in str(properties)
    assert tools["compute_tracking_error"].description


def test_calls_the_real_engine(mcp_server_command):
    async def run():
        async with engine_tools(mcp_server_command) as tools:
            te = next(t for t in tools if t.name == "compute_tracking_error")
            return await te.ainvoke(
                {
                    "index_id": "us_large_cap_30",
                    "basket": {"positions": [{"ticker": "AAPL", "weight": 1.0}]},
                }
            )

    report = _structured(asyncio.run(run()))
    assert report["tracking_error_bps"] > 0
    assert "Information Technology" in report["active_weight_by_sector"]


def test_an_engine_error_comes_back_as_data(mcp_server_command):
    async def run():
        async with engine_tools(mcp_server_command) as tools:
            te = next(t for t in tools if t.name == "compute_tracking_error")
            return await te.ainvoke(
                {
                    "args": {
                        "index_id": "sp500",
                        "basket": {"positions": [{"ticker": "AAPL", "weight": 1.0}]},
                    },
                    "id": "call-1",
                    "name": "compute_tracking_error",
                    "type": "tool_call",
                }
            )

    message = asyncio.run(run())
    assert message.status == "error"
    assert _structured(message.content) == {"kind": "unknown_index", "index_id": "sp500"}
