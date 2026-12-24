# Using the MCP server

`mcp-server` serves the three engine tools over MCP (stdio): `optimize_basket`,
`compute_tracking_error` and `simulate_rebalance`. Their contract is in
[AGENTS.md](../AGENTS.md) and their JSON shapes in [SPECS.md §2](SPECS.md). This page shows
how to call them from real MCP clients: MCP Inspector and Claude Desktop.

The same operations are also served over HTTP for the dashboard (`make run-api`, see the
module doc in `mcp-server/src/http.rs`).

## Build

```bash
cargo build --release -p mcp-server
# binary: target/release/mcp-server
```

Run with no arguments, the binary speaks MCP on stdin/stdout and logs only to stderr. MCP
clients start it themselves as a child process: you don't run it in a terminal.

## MCP Inspector

[MCP Inspector](https://github.com/modelcontextprotocol/inspector) needs Node.js. Run it from
the repo root.

Interactive UI: open the URL it prints, click **Connect**, then **Tools → List Tools**.

```bash
npx @modelcontextprotocol/inspector ./target/release/mcp-server
```

CLI mode, which prints the JSON result and is handy for scripted checks:

```bash
npx @modelcontextprotocol/inspector --cli ./target/release/mcp-server --method tools/list

npx @modelcontextprotocol/inspector --cli ./target/release/mcp-server \
  --method tools/call --tool-name optimize_basket \
  --tool-args-json '{"index_id":"us_large_cap_30","constraints":{"max_positions":10,"max_weight":0.15}}'
```

`tools/list` returns the three tools with their descriptions and input schemas (generated
from the engine types). A tool error exits with a non-zero status and prints the
structured error (see [Errors](#errors)).

## Claude Desktop (Windows host, server in WSL)

Claude Desktop runs on Windows; the server is built inside WSL. Claude Desktop starts it
through `wsl.exe`. Edit `%APPDATA%\Claude\claude_desktop_config.json` (Claude Desktop:
**Settings → Developer → Edit Config**):

```json
{
  "mcpServers": {
    "etf-replication-engine": {
      "command": "wsl.exe",
      "args": [
        "-d", "Ubuntu",
        "--exec", "/home/<you>/etf-replication-engine/target/release/mcp-server"
      ]
    }
  }
}
```

- Replace `Ubuntu` with your distribution (`wsl.exe -l -v` lists them) and `<you>` with
  your WSL user name. Use the absolute Linux path of the release binary.
- `--exec` runs the binary directly, without a login shell, so nothing from shell startup
  files is written to stdout (which would corrupt the protocol).
- Build the release binary in WSL first, then restart Claude Desktop. The server appears
  under the tools menu with its three tools.
- To check the setup, ask for example: "Optimize the us_large_cap_30 basket with at most 10
  positions, then tell me what it would cost to get there from 100% AAPL at 10 bps." Claude
  should call `optimize_basket`, then `simulate_rebalance`.

On Linux or macOS, use the binary path directly as `command`, with no `args`.

## Example calls

Every result below was produced with MCP Inspector 2.20 (CLI mode) against this build. Each
result comes back as `structuredContent` plus the same JSON as text; only
`structuredContent` is shown. Weights are fractions, tracking error, volatility and costs
are in basis points (bps). Floats are printed as the server returns them.

### `optimize_basket`

At most 10 positions, each at most 15%:

```json
{"index_id": "us_large_cap_30", "constraints": {"max_positions": 10, "max_weight": 0.15}}
```

```json
{
  "feasible": true,
  "basket": {
    "positions": [
      {"ticker": "AAPL", "weight": 0.15},
      {"ticker": "AMZN", "weight": 0.11249999999999999},
      {"ticker": "GOOGL", "weight": 0.1},
      {"ticker": "JNJ", "weight": 0.065},
      {"ticker": "JPM", "weight": 0.07749999999999999},
      {"ticker": "META", "weight": 0.07749999999999999},
      {"ticker": "MSFT", "weight": 0.15},
      {"ticker": "NVDA", "weight": 0.13449999999999987},
      {"ticker": "UNH", "weight": 0.0675},
      {"ticker": "XOM", "weight": 0.0655}
    ]
  },
  "expected_tracking_error_bps": 365.55466100319256,
  "infeasible_reason": null
}
```

An infeasible constraint set is a normal result, not an error. It names the binding
constraint:

```json
{"index_id": "us_large_cap_30", "constraints": {"max_positions": 5, "max_weight": 0.1}}
```

```json
{
  "feasible": false,
  "basket": null,
  "expected_tracking_error_bps": null,
  "infeasible_reason": "max_positions=5 × max_weight=0.1 = 0.5 < 1: 5 positions cannot hold the whole basket; raise max_positions or max_weight"
}
```

### `compute_tracking_error`

A three-stock basket over the last 126 trading days:

```json
{
  "index_id": "us_large_cap_30",
  "basket": {"positions": [
    {"ticker": "AAPL", "weight": 0.4},
    {"ticker": "MSFT", "weight": 0.3},
    {"ticker": "JPM", "weight": 0.3}
  ]},
  "lookback_days": 126
}
```

```json
{
  "tracking_error_bps": 1050.3125305235324,
  "basket_volatility_bps": 1600.5513143227904,
  "index_volatility_bps": 842.6099122033721,
  "active_weight_by_sector": {
    "Communication Services": -0.125,
    "Consumer Discretionary": -0.125,
    "Consumer Staples": -0.07,
    "Energy": -0.065,
    "Financials": 0.21500000000000002,
    "Health Care": -0.08,
    "Industrials": -0.048,
    "Information Technology": 0.36,
    "Materials": -0.033,
    "Utilities": -0.028999999999999998
  }
}
```

The sector breakdown explains the figure: the basket is overweight Information Technology
(+36%) and Financials (+21.5%) and holds nothing in the other eight sectors.

### `simulate_rebalance`

From 50/50 AAPL/MSFT to 40/40/20 with NVDA, at 10 bps:

```json
{
  "current_basket": {"positions": [
    {"ticker": "AAPL", "weight": 0.5},
    {"ticker": "MSFT", "weight": 0.5}
  ]},
  "target_basket": {"positions": [
    {"ticker": "AAPL", "weight": 0.4},
    {"ticker": "MSFT", "weight": 0.4},
    {"ticker": "NVDA", "weight": 0.2}
  ]},
  "constraints": {"transaction_cost_bps": 10}
}
```

```json
{
  "trades": [
    {"ticker": "AAPL", "direction": "sell", "delta_weight": 0.09999999999999998},
    {"ticker": "MSFT", "direction": "sell", "delta_weight": 0.09999999999999998},
    {"ticker": "NVDA", "direction": "buy", "delta_weight": 0.2}
  ],
  "turnover": 0.19999999999999998,
  "total_cost_bps": 1.9999999999999998
}
```

Turnover is the sum of absolute weight changes divided by 2 (0.4 / 2 = 0.2). The cost is
10 bps × 0.2 = 2 bps.

## Errors

An input the engine rejects comes back as a tool error (`isError: true`). Its
`structuredContent` is the `ToolError`, tagged by `kind` (SPECS §2):

```json
{"index_id": "us_large_cap_30", "basket": {"positions": [{"ticker": "ZZZZ", "weight": 1}]}}
```

```json
{"kind": "unknown_ticker", "ticker": "ZZZZ"}
```

The other kinds are `unknown_index`, `invalid_constraints`, `invalid_basket`,
`infeasible` and `solver_error`, each with a field that names the problem.
