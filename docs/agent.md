# Using the agent

The agent (`src/agent/`) is a LangChain tool-calling loop on Azure OpenAI. It answers questions
about replicating `us_large_cap_30` by calling the engine's three tools through `mcp-server`,
and it follows the behavior contract in [AGENTS.md](../AGENTS.md): every figure comes from a
tool, it asks when a request is ambiguous, and it reports a tool's error as the tool gave it.

For now it runs as a chat in the terminal. The dashboard's chat panel is not wired to it yet.

## Configure

The agent reads its settings from environment variables, or from a dotenv file at the repo root
(gitignored). Copy `.env.example` and fill in the values. The names are:

| Variable | What it is |
| --- | --- |
| `AZURE_OPENAI_ENDPOINT` | Your Azure OpenAI resource, e.g. `https://<resource>.openai.azure.com/` |
| `AZURE_OPENAI_API_KEY` | Its key. Never commit it |
| `AZURE_OPENAI_DEPLOYMENT` | The name of the chat model deployment to use |
| `AZURE_OPENAI_API_VERSION` | The API version your deployment supports |
| `MCP_SERVER_COMMAND` | Optional. How to start the MCP server. Default: `cargo run --quiet -p mcp-server` |

If a required variable is missing, the agent stops before starting anything and names it:

```text
$ make run-agent
agent: missing Azure OpenAI configuration: AZURE_OPENAI_ENDPOINT, AZURE_OPENAI_API_KEY, ...
```

## Chat

```sh
uv sync
make run-agent   # or: uv run python -m agent
```

The agent starts `mcp-server` as a child process and keeps it for the whole session. Each step
of a turn is printed as it happens: `->` when the model calls a tool, `<-` when the engine
answers (`ok` or `error`), then `agent>` for the answer. The conversation history is kept
between questions, so a follow-up such as "now allow 15 positions" has its context. Ctrl-D
quits.

The session below ran against the real engine. A scripted model stood in for Azure OpenAI, so
the wording of the answer is illustrative, but every figure in it is the engine's:

```text
ETF replication agent. Ask about the us_large_cap_30 index; every figure comes from the engine. Ctrl-D to quit.
you> Optimize us_large_cap_30 with at most 12 names and 10% max weight at 10 bps, then tell me what it costs to get there from AAPL 50%, MSFT 30%, XOM 20%.
  -> optimize_basket({"index_id":"us_large_cap_30","constraints":{"max_weight":0.1,"max_positions":12,"transaction_cost_bps":10},"current_basket":{...}})
  <- optimize_basket: ok
  -> simulate_rebalance({"current_basket":{...},"target_basket":{...},"constraints":{"transaction_cost_bps":10}})
  <- simulate_rebalance: ok
agent> The proposal holds 12 names with an expected tracking error of 309.7 bps. Getting there from your basket takes 12 trades, a turnover of 0.70 and an estimated cost of 7.0 bps.
```

What to try:

- "What is the tracking error of AAPL 50%, MSFT 30%, XOM 20% over the last 60 days, and which
  sectors drive it?"
- "Replicate the index with at most 1% per stock." The engine reports this as infeasible, and
  the agent should quote its reason.
- "Rebalance the fund." This is ambiguous, so the agent should ask which constraints and which
  current basket to use.

## Chat over HTTP

`make run-agent-api` (or `uv run python -m agent.server [--host ADDR] [--port N]`) serves the
same agent on `127.0.0.1:8090`, for the dashboard's chat panel (ADR 0003). It needs the same
Azure settings as the terminal chat, and refuses to start without them.

- `POST /chat` takes the whole conversation and returns the reply and the tool calls of the
  turn. The server keeps no session: send the earlier user and assistant messages each time.

  ```json
  {"messages": [{"role": "user", "content": "TE of 50/50 AAPL MSFT over 60 days?"}]}
  ```

  ```json
  {
    "reply": "...",
    "tool_calls": [
      {"name": "compute_tracking_error", "args": {"...": "..."}, "ok": true, "error": null}
    ]
  }
  ```

  A failed tool call has `ok: false` and the engine's error in `error`. A failure of the model
  or of the MCP session is a `502` with `{"kind": "agent_error", "reason": ...}`. An invalid
  conversation (empty, not ending with the user, unknown role) is a `422`.
- `GET /health` answers `{"status": "ok"}`.

Like the HTTP API, it has no authentication: keep it on `127.0.0.1`.

## How it is built

| Module | Role |
| --- | --- |
| `agent.config` | Reads and checks the settings. The key is hidden from `repr` |
| `agent.tools` | Starts `mcp-server` over stdio and loads its three tools with their JSON schemas. An engine error reaches the model as an error tool message carrying the engine's JSON |
| `agent.core` | The system prompt that encodes the AGENTS.md contract, the Azure chat model, and `build_agent(model, tools)` |
| `agent.cli` | The terminal chat |

The chat model is a parameter of `build_agent`, so the tests use a scripted fake model and need
no key or network.

## Tests

`uv run pytest` builds `mcp-server` once and runs every Python test against the real engine:

- `tests/test_tools.py`: the tools load and run, and engine errors come back as data;
- `tests/test_scenarios.py`: chaining, infeasible constraints and unknown tickers, played by a
  fake model through the real agent loop;
- `tests/test_cli.py`: a two-question chat, the missing-configuration exit and Ctrl-D.

A real model's behaviour (asking when it should, re-checking after a change) is scored by the
evaluation in [eval/](../eval/README.md).
