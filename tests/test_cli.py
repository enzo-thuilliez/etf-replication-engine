import asyncio
import io

import pytest
from langchain_core.messages import AIMessage, HumanMessage, ToolMessage

from agent import cli
from fakes import PolicyModel, call, tool_messages


def lines_then_eof(*lines: str):
    pending = list(lines)

    def read(prompt: str) -> str:
        if not pending:
            raise EOFError
        return pending.pop(0)

    return read


def test_chats_with_the_real_engine_keeps_history_and_shows_tool_calls(mcp_server_command):
    seen_turns = []

    def policy(messages):
        human_turns = [m for m in messages if isinstance(m, HumanMessage)]
        seen_turns.append(len(human_turns))
        if not tool_messages(messages[messages.index(human_turns[-1]) :]):
            return call(
                "compute_tracking_error",
                {
                    "index_id": "us_large_cap_30",
                    "basket": {"positions": [{"ticker": "AAPL", "weight": 1.0}]},
                },
                f"te-{len(human_turns)}",
            )
        return AIMessage(content=f"answer {len(human_turns)}")

    out = io.StringIO()
    history = asyncio.run(
        cli.chat(
            PolicyModel(policy=policy),
            mcp_server_command,
            read=lines_then_eof("TE of all-AAPL?", "", "And again?"),
            out=out,
        )
    )

    text = out.getvalue()
    assert text.startswith(cli.BANNER)
    assert text.count("  -> compute_tracking_error(") == 2
    assert text.count("  <- compute_tracking_error: ok") == 2
    assert "agent> answer 1" in text
    assert "agent> answer 2" in text
    # The second turn sees the first: the history is kept, the blank line is skipped.
    assert max(seen_turns) == 2
    assert [m.content for m in history if isinstance(m, HumanMessage)] == [
        "TE of all-AAPL?",
        "And again?",
    ]


def test_tool_errors_are_shown_as_errors():
    lines = cli.describe(
        ToolMessage(content="{}", name="optimize_basket", tool_call_id="x", status="error")
    )
    assert lines == ["  <- optimize_basket: error"]


def test_a_missing_azure_configuration_exits_with_a_clear_message(monkeypatch, capsys, tmp_path):
    for name in (
        "AZURE_OPENAI_ENDPOINT",
        "AZURE_OPENAI_API_KEY",
        "AZURE_OPENAI_DEPLOYMENT",
        "AZURE_OPENAI_API_VERSION",
    ):
        monkeypatch.delenv(name, raising=False)
    monkeypatch.chdir(tmp_path)  # no dotenv file here

    assert cli.main() == 2
    error = capsys.readouterr().err
    assert "AZURE_OPENAI_ENDPOINT" in error
    assert "AZURE_OPENAI_API_KEY" in error


@pytest.mark.parametrize("stop", [EOFError, KeyboardInterrupt])
def test_ctrl_d_or_ctrl_c_at_the_prompt_quits(stop):
    def read(prompt):
        raise stop

    assert asyncio.run(cli.repl(agent=None, read=read, out=io.StringIO())) == []
