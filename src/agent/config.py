"""Agent configuration, read from the environment only.

Secrets (the Azure OpenAI key) never live in the repository: they come from environment
variables, or from a local dotenv file that is gitignored (see `.env.example`).
"""

from __future__ import annotations

import os
import shlex
from collections.abc import Mapping
from dataclasses import dataclass, field
from pathlib import Path

from dotenv import dotenv_values

REQUIRED_AZURE_VARS = (
    "AZURE_OPENAI_ENDPOINT",
    "AZURE_OPENAI_API_KEY",
    "AZURE_OPENAI_DEPLOYMENT",
    "AZURE_OPENAI_API_VERSION",
)
"""The Azure OpenAI settings the agent cannot run without."""

DEFAULT_MCP_SERVER_COMMAND = "cargo run --quiet -p mcp-server"
"""How to start the MCP server when `MCP_SERVER_COMMAND` is not set (from the repo root)."""

DOTENV_FILENAME = ".env"


class ConfigError(Exception):
    """A required setting is missing or invalid; the message names it."""


@dataclass(frozen=True)
class AzureOpenAIConfig:
    endpoint: str
    api_key: str = field(repr=False)
    deployment: str
    api_version: str


@dataclass(frozen=True)
class AgentConfig:
    azure: AzureOpenAIConfig
    mcp_server_command: tuple[str, ...]
    """argv of the MCP server process, started over stdio."""


def mcp_server_command(env: Mapping[str, str]) -> tuple[str, ...]:
    """The MCP server's argv, from `MCP_SERVER_COMMAND` or the default."""
    raw = env.get("MCP_SERVER_COMMAND", "").strip() or DEFAULT_MCP_SERVER_COMMAND
    argv = tuple(shlex.split(raw))
    if not argv:
        raise ConfigError("MCP_SERVER_COMMAND is empty")
    return argv


def load_config(env: Mapping[str, str] | None = None) -> AgentConfig:
    """Builds the configuration from `env` (default: the process environment plus the dotenv
    file in the current directory).

    Raises:
        ConfigError: naming every required variable that is missing or empty.
    """
    if env is None:
        env = load_env()
    missing = [name for name in REQUIRED_AZURE_VARS if not env.get(name, "").strip()]
    if missing:
        raise ConfigError(
            "missing Azure OpenAI configuration: "
            + ", ".join(missing)
            + " (set them in the environment or in a dotenv file, see .env.example)"
        )
    return AgentConfig(
        azure=AzureOpenAIConfig(
            endpoint=env["AZURE_OPENAI_ENDPOINT"].strip(),
            api_key=env["AZURE_OPENAI_API_KEY"].strip(),
            deployment=env["AZURE_OPENAI_DEPLOYMENT"].strip(),
            api_version=env["AZURE_OPENAI_API_VERSION"].strip(),
        ),
        mcp_server_command=mcp_server_command(env),
    )


def load_env(dotenv_path: Path | None = None) -> dict[str, str]:
    """The process environment, completed by the dotenv file (the environment wins)."""
    path = dotenv_path if dotenv_path is not None else Path.cwd() / DOTENV_FILENAME
    from_file = {k: v for k, v in dotenv_values(path).items() if v is not None}
    return {**from_file, **os.environ}
