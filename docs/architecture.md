# Architecture

How the pieces fit together as of Phase 5. The domain problem is in
[PROJECT.md](../PROJECT.md), the data model and tool shapes in [SPECS.md](SPECS.md), and the
tool and agent contract in [AGENTS.md](../AGENTS.md). Decisions with trade-offs are recorded in
[DECISIONS.md](../DECISIONS.md).

## Components

```mermaid
flowchart LR
    subgraph clients["Clients"]
        agent["Agent<br/>src/agent · Python, LangChain"]
        inspector["MCP Inspector / Claude Desktop"]
        web["Dashboard<br/>web/ · React, Vite"]
    end
    subgraph server["mcp-server (Rust binary)"]
        mcp["MCP tools<br/>rmcp, stdio"]
        http["HTTP API<br/>axum, 127.0.0.1:8080"]
    end
    engine["engine (Rust library)<br/>good_lp + HiGHS"]
    data[("data/*.csv<br/>embedded at build")]

    agent -- "MCP (stdio, spawns the server)" --> mcp
    agent -. "chat" .-> azure["Azure OpenAI"]
    inspector -- "MCP" --> mcp
    web -- "/api via Vite proxy" --> http
    mcp --> engine
    http --> engine
    engine --> data
```

| Component | Role | Interface |
| --- | --- | --- |
| `engine` | All the numbers: data model and validation, tracking error, LP/MIP basket optimization, rebalance simulation. Pure and deterministic, with no I/O beyond the embedded dataset. | Rust functions `optimize_basket`, `compute_tracking_error`, `simulate_rebalance` over a `Dataset` |
| `mcp-server` (MCP) | Serves the three functions as MCP tools for LLM clients. | `mcp-server` (stdio); see [mcp-usage.md](mcp-usage.md) |
| `mcp-server` (HTTP) | Serves the same three functions, plus read-only `GET /indices/{id}` and `GET /securities`, for the dashboard. | `mcp-server http [--host ADDR] [--port N]`; see [SPECS.md §2](SPECS.md) |
| `web` | Dashboard: optimize workflow, composition view, tracking error panel, rebalance view, chat panel shell. | Browser; see [dashboard.md](dashboard.md) |
| `src/agent` | LangChain + Azure OpenAI agent over the MCP tools, under the AGENTS.md behavior contract (every number from a tool, ask when ambiguous, report tool failures exactly, chain tools). | `make run-agent` (terminal chat); see [agent.md](agent.md) |

## Data flow of one dashboard run

1. **Load:** `App` loads `GET /indices/us_large_cap_30` and `GET /securities` through the Vite
   proxy.
2. **Optimize:** the form is validated in the browser with the engine's rules, then
   `POST /optimize_basket`. The engine builds the LP (or MIP when `max_positions` is set), solves
   it with HiGHS, and recomputes the real tracking error of the proposal.
3. **Explain:** the dashboard shows the proposal against the index and calls
   `POST /compute_tracking_error` for the volatilities and the active weight by sector.
4. **Cost:** with a current basket, `POST /simulate_rebalance` returns the trades, turnover
   and cost.

Every step returns either a result (`200`, an infeasible proposal included) or a JSON error
with a `kind`: a `ToolError` from the engine, or a `RequestError` from the HTTP layer.

## Data flow of one agent turn

1. **Start:** `make run-agent` reads the Azure OpenAI configuration from the environment and
   starts `mcp-server` as a child process over stdio, keeping one MCP session for the chat.
2. **Ask:** the user's message and the history go to the Azure OpenAI deployment with the system
   prompt from `agent.core` and the three tool schemas served by the server.
3. **Call:** when the model asks for a tool, the agent calls it over MCP. A tool error (an
   infeasible constraint, an unknown ticker) comes back as an error result with the engine's
   JSON, and the model is told to report that reason as is.
4. **Answer:** the loop ends when the model answers in text. Every number in that answer must come
   from a tool result of the same conversation.

The web chat panel is still a disabled shell: how it reaches the agent is an open decision.

## Design choices

- **One engine, two transports.** MCP and HTTP handlers are thin wrappers over the same engine
  functions, so the agent and the dashboard can never disagree on a number.
- **Types flow from Rust.** The engine's structs derive `schemars` (MCP input/output schemas)
  and `ts-rs` (`web/src/types`). CI fails if the generated TypeScript is stale.
- **Errors are data.** Infeasibility and bad input come back as typed values naming the
  constraint at fault, never as a silently relaxed solution (AGENTS.md principle 3).
- **Determinism.** The dataset is embedded at build time and the solver runs single-threaded
  with fixed settings, so identical inputs give identical outputs (AGENTS.md principle 2).
- **Local only.** The HTTP API binds to `127.0.0.1` with no auth and no CORS. The dashboard
  reaches it through a proxy: Vite in development, nginx in Docker. In Docker the API binds
  `0.0.0.0` inside its container, but compose publishes every port on the host's `127.0.0.1`
  only ([deployment.md](deployment.md)).
