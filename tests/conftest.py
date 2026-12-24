"""Shared fixtures: the real `mcp-server` binary, built once per test session."""

from __future__ import annotations

import os
import shlex
import subprocess
from pathlib import Path

import pytest

REPO_ROOT = Path(__file__).resolve().parent.parent


@pytest.fixture(scope="session")
def mcp_server_command() -> tuple[str, ...]:
    """argv of the real MCP server: `MCP_SERVER_COMMAND` if set, else a fresh debug build.

    The tests talk to the real Rust engine over stdio, with no network and no LLM.
    """
    override = os.environ.get("MCP_SERVER_COMMAND", "").strip()
    if override:
        return tuple(shlex.split(override))
    subprocess.run(
        ["cargo", "build", "--quiet", "-p", "mcp-server"],
        cwd=REPO_ROOT,
        check=True,
    )
    return (str(REPO_ROOT / "target" / "debug" / "mcp-server"),)
