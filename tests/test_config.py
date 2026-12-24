from pathlib import Path

import pytest

from agent.config import (
    DEFAULT_MCP_SERVER_COMMAND,
    REQUIRED_AZURE_VARS,
    ConfigError,
    load_config,
    load_env,
)

FULL = {
    "AZURE_OPENAI_ENDPOINT": "https://example.openai.azure.com/",
    "AZURE_OPENAI_API_KEY": "test-key",
    "AZURE_OPENAI_DEPLOYMENT": "gpt-test",
    "AZURE_OPENAI_API_VERSION": "2026-01-01",
}


def test_reads_the_azure_settings_and_defaults_the_mcp_command():
    config = load_config(FULL)
    assert config.azure.endpoint == "https://example.openai.azure.com/"
    assert config.azure.deployment == "gpt-test"
    assert config.azure.api_version == "2026-01-01"
    assert config.mcp_server_command == tuple(DEFAULT_MCP_SERVER_COMMAND.split())


def test_the_api_key_never_shows_in_the_repr():
    assert "test-key" not in repr(load_config(FULL))


def test_names_every_missing_variable():
    with pytest.raises(ConfigError) as error:
        load_config({"AZURE_OPENAI_ENDPOINT": "https://x", "AZURE_OPENAI_API_KEY": "  "})
    message = str(error.value)
    for name in REQUIRED_AZURE_VARS[1:]:
        assert name in message
    assert "AZURE_OPENAI_ENDPOINT" not in message


def test_mcp_server_command_is_split_like_a_shell():
    env = {**FULL, "MCP_SERVER_COMMAND": "./target/release/mcp-server --flag 'a b'"}
    assert load_config(env).mcp_server_command == ("./target/release/mcp-server", "--flag", "a b")


def test_dotenv_file_completes_the_environment(tmp_path: Path, monkeypatch: pytest.MonkeyPatch):
    dotenv = tmp_path / "settings.env"
    dotenv.write_text("AZURE_OPENAI_DEPLOYMENT=from-file\nAZURE_OPENAI_API_VERSION=v1\n")
    monkeypatch.setenv("AZURE_OPENAI_DEPLOYMENT", "from-env")
    monkeypatch.delenv("AZURE_OPENAI_API_VERSION", raising=False)
    env = load_env(dotenv)
    assert env["AZURE_OPENAI_DEPLOYMENT"] == "from-env"
    assert env["AZURE_OPENAI_API_VERSION"] == "v1"


def test_a_missing_dotenv_file_is_fine(tmp_path: Path):
    assert isinstance(load_env(tmp_path / "absent.env"), dict)
