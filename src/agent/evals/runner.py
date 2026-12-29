"""Runs the agent on the golden scenarios and writes the score report.

`make eval` or `uv run python -m agent.evals [--scenario ID ...] [--label NAME]`. The model is
the configured Azure OpenAI deployment; tests pass a fake one.
"""

from __future__ import annotations

import argparse
import asyncio
import sys
from collections.abc import Callable, Sequence
from datetime import UTC, datetime
from pathlib import Path
from typing import TextIO

from langchain_core.language_models import BaseChatModel

from agent.config import ConfigError, load_config
from agent.core import build_model
from agent.evals.harness import report_json, report_markdown, run_all, summarize
from agent.evals.scenarios import SCENARIOS_PATH, Scenario, load
from agent.tools import engine_tools

REPORTS_DIR = SCENARIOS_PATH.parent / "reports"


def parse_args(argv: Sequence[str] | None) -> argparse.Namespace:
    parser = argparse.ArgumentParser(prog="python -m agent.evals", description=__doc__)
    parser.add_argument(
        "--scenario",
        action="append",
        default=[],
        metavar="ID",
        help="run only this scenario (repeatable); default: all",
    )
    parser.add_argument(
        "--label",
        help="report folder name under eval/reports/ (default: the UTC time of the run)",
    )
    parser.add_argument("--out", type=Path, default=REPORTS_DIR, help=argparse.SUPPRESS)
    return parser.parse_args(argv)


def select(scenarios: list[Scenario], ids: Sequence[str]) -> list[Scenario]:
    """The scenarios named in `ids` (all when empty); an unknown id is an error naming it."""
    if not ids:
        return scenarios
    by_id = {s.id: s for s in scenarios}
    unknown = [i for i in ids if i not in by_id]
    if unknown:
        raise SystemExit(f"unknown scenario id: {', '.join(unknown)}")
    return [by_id[i] for i in ids]


async def evaluate(
    model_for: Callable[[Scenario], BaseChatModel],
    command: Sequence[str],
    scenarios: Sequence[Scenario],
    folder: Path,
    out: TextIO | None = None,
) -> dict:
    """Scores `scenarios`, writes `report.json` and `report.md` in `folder`, returns the summary."""
    out = out or sys.stdout
    async with engine_tools(command) as tools:
        results = await run_all(model_for, tools, scenarios)
    scores = [score for _, score in results]
    folder.mkdir(parents=True, exist_ok=True)
    (folder / "report.json").write_text(report_json(scores))
    markdown = report_markdown(scores)
    (folder / "report.md").write_text(markdown)
    print(markdown, file=out)
    print(f"Report written to {folder}", file=out)
    return summarize(scores)


def main(
    argv: Sequence[str] | None = None,
    model_for: Callable[[Scenario], BaseChatModel] | None = None,
    command: Sequence[str] | None = None,
) -> int:
    args = parse_args(argv)
    scenarios = select(load(), args.scenario)
    if model_for is None or command is None:
        try:
            config = load_config()
        except ConfigError as error:
            print(f"eval: {error}", file=sys.stderr)
            return 2
        model = build_model(config.azure)
        model_for = model_for or (lambda _scenario: model)
        command = command or config.mcp_server_command
    label = args.label or datetime.now(UTC).strftime("%Y-%m-%dT%H%M%SZ")
    asyncio.run(evaluate(model_for, command, scenarios, args.out / label))
    return 0
