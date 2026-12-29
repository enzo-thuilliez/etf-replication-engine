import json

import pytest
from langchain_core.messages import AIMessage

from agent.evals import runner
from fakes import PolicyModel


def polite_refusal(scenario):
    """A model that never calls a tool: right only on the clarifying scenarios."""
    return PolicyModel(policy=lambda messages: AIMessage(content="Which basket do you mean?"))


def test_writes_both_reports_for_the_chosen_scenarios(mcp_server_command, tmp_path, capsys):
    code = runner.main(
        [
            "--scenario",
            "ambiguous-rebalance",
            "--scenario",
            "te-basic",
            "--label",
            "run1",
            "--out",
            str(tmp_path),
        ],
        model_for=polite_refusal,
        command=mcp_server_command,
    )

    assert code == 0
    report = json.loads((tmp_path / "run1" / "report.json").read_text())
    assert [s["scenario_id"] for s in report["scenarios"]] == ["ambiguous-rebalance", "te-basic"]
    assert report["summary"]["scenarios"] == 2
    assert report["summary"]["passed"] == 1  # asks on the ambiguous one, fails the other
    markdown = (tmp_path / "run1" / "report.md").read_text()
    assert "| ambiguous-rebalance | yes |" in markdown
    assert "| te-basic | no |" in markdown
    printed = capsys.readouterr().out
    assert "| **all** | 1/2 |" in printed
    assert str(tmp_path / "run1") in printed


def test_an_unknown_scenario_id_is_named():
    with pytest.raises(SystemExit, match="nope"):
        runner.main(["--scenario", "nope"], model_for=polite_refusal, command=("x",))


def test_a_missing_azure_configuration_stops_before_running(monkeypatch, tmp_path, capsys):
    for name in (
        "AZURE_OPENAI_ENDPOINT",
        "AZURE_OPENAI_API_KEY",
        "AZURE_OPENAI_DEPLOYMENT",
        "AZURE_OPENAI_API_VERSION",
    ):
        monkeypatch.delenv(name, raising=False)
    monkeypatch.chdir(tmp_path)

    assert runner.main(["--out", str(tmp_path)]) == 2
    assert "AZURE_OPENAI_ENDPOINT" in capsys.readouterr().err
    assert not any(tmp_path.iterdir())
