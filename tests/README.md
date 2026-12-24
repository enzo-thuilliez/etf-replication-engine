# Tests

Cross-stack integration tests (e.g. agent → MCP server → engine, end-to-end) and Python unit
tests. Rust unit/integration tests stay inside their own crate (`engine/tests/`,
`mcp-server/tests/`), per standard Rust convention — don't put Rust tests here.

The agent tests talk to the real `mcp-server` over stdio, with no LLM and no network.
`conftest.py` builds it once per run (`cargo build -p mcp-server`); set `MCP_SERVER_COMMAND` to
use another binary.
