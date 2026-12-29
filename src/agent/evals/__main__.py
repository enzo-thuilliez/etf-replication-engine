"""`uv run python -m agent.evals` / `make eval`: score the agent on the golden scenarios."""

import sys

from agent.evals.runner import main

if __name__ == "__main__":
    sys.exit(main())
