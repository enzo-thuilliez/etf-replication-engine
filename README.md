<div align="center">

# ETF Replication Engine

**Track an index with fewer trades. A Rust optimizer, driven by an LLM agent over MCP.**

[![CI](https://github.com/enzo-thuilliez/etf-replication-engine/actions/workflows/ci.yml/badge.svg)](https://github.com/enzo-thuilliez/etf-replication-engine/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-111?style=flat-square)](LICENSE)
![Rust](https://img.shields.io/badge/engine-Rust%20%2B%20HiGHS-111?style=flat-square)
![MCP](https://img.shields.io/badge/tools-MCP-111?style=flat-square)

[What it does](#what-it-does) · [How it works](#how-it-works) · [Stack](#stack) · [Development](#development) · [Roadmap](https://github.com/enzo-thuilliez/etf-replication-engine/milestones)

</div>

An ETF has to hold a basket that behaves like its benchmark index. Holding every constituent
at exact weight is expensive, and every rebalance costs money in spreads and commissions. The
engine finds the basket that tracks the index as closely as possible for the least trading,
and an agent lets you ask for it in plain language: *"rebalance against the new weights, keep
turnover under 5%, what does it cost me in tracking error?"*

> **Status:** the optimizer, the MCP tools, the HTTP API and the dashboard work. The agent runs as
> a terminal chat ([docs/agent.md](docs/agent.md)) and has an evaluation harness
> ([eval/](eval/)). Everything runs locally or in Docker ([docs/deployment.md](docs/deployment.md)).
> See the [roadmap](https://github.com/enzo-thuilliez/etf-replication-engine/milestones).

## What it does

- **Basket optimization.** Pick holdings and weights that minimize tracking error under
  constraints: max positions, turnover budget, weight bounds.
- **Tracking error.** Measure how far a basket drifts from its benchmark.
- **Rebalance simulation.** Compare the trades, cost and tracking error of a rebalance before
  making it.
- **Agent interface.** The same functions are exposed as MCP tools, so an LLM agent can call,
  combine and explain them.
- **Dashboard.** A React UI for the basket, tracking error and rebalance costs.

The domain problem is laid out in [PROJECT.md](PROJECT.md). The tool contract is in
[AGENTS.md](AGENTS.md).

## How it works

```mermaid
flowchart LR
    agent["LLM agent<br/>Python · LangChain"] -- "MCP" --> server["mcp-server<br/>rmcp + axum"]
    web["Web dashboard<br/>React"] -- "HTTP" --> server
    server --> engine["engine<br/>Rust · good_lp / HiGHS"]
    %% agent: src/agent
    %% web: web/src
    %% server: mcp-server/src
    %% engine: engine/src
```

1. `engine` is a pure Rust library holding all the optimization logic, solved as an LP/MIP
   with HiGHS.
2. `mcp-server` exposes the engine twice, as MCP tools for the agent and as an HTTP API for
   the dashboard. Both paths call the same functions.
3. The agent (LangChain + Azure OpenAI) and the dashboard are thin clients on top.

More in [docs/architecture.md](docs/architecture.md) and [docs/SPECS.md](docs/SPECS.md). To use the dashboard, see [docs/dashboard.md](docs/dashboard.md); to call the tools from MCP Inspector or Claude Desktop, [docs/mcp-usage.md](docs/mcp-usage.md).

## Stack

| Layer | Tech |
| --- | --- |
| Optimizer | Rust, [`good_lp`](https://crates.io/crates/good_lp) + HiGHS |
| Tool server | Rust, [`rmcp`](https://github.com/modelcontextprotocol/rust-sdk), [`axum`](https://github.com/tokio-rs/axum) |
| Dashboard | React, TypeScript, Vite; types generated from Rust |
| Agent | Python, LangChain, Azure OpenAI, [`uv`](https://docs.astral.sh/uv/) |
| Evaluation | [`deepeval`](https://github.com/confident-ai/deepeval), [`ragas`](https://github.com/explodinggradients/ragas) |

## Development

Requires Rust stable, Node 22 with pnpm, and Python 3.11+ with `uv`.

```sh
pnpm -C web install  # once: dashboard dependencies
make build      # cargo build --workspace
make test       # Rust, Python and web tests
make lint       # clippy (pedantic), rustfmt, ruff, eslint
make gen-types  # regenerate web/src/types from the Rust structs
make run-mcp    # MCP server over stdio
make run-api    # HTTP API on 127.0.0.1:8080
make run-web    # dashboard dev server (proxies /api to make run-api)
make run-agent  # agent
```

## Run with Docker

Only Docker is needed:

```sh
make docker-up      # API on 127.0.0.1:8080, dashboard on http://127.0.0.1:8081
make docker-agent   # terminal chat with the agent (Azure settings in your dotenv file)
make docker-down
```

Both ports stay on `127.0.0.1`: the API has no auth. Details in
[docs/deployment.md](docs/deployment.md).

## Contributing

`make help` lists every target. Humans and coding agents follow the same workflow:
[AGENTS.md](AGENTS.md) and [CONTRIBUTING.md](CONTRIBUTING.md).

## Repository layout

```text
engine/        Rust: optimization library
engine-wasm/   Rust: tracking error and rebalance compiled to WebAssembly
mcp-server/    Rust: MCP tools + HTTP API over the engine
web/           React dashboard
src/agent/     Python agent (MCP client)
eval/          agent evaluation
docs/          architecture and specs
```

## License

[MIT](LICENSE)
