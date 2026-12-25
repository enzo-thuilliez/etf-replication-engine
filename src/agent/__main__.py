"""Dev entrypoint: `uv run python -m agent` / `make run-agent` starts a terminal chat."""

import sys

from agent.cli import main

if __name__ == "__main__":
    sys.exit(main())
