# Using the dashboard

The dashboard (`web/`) is a React app over the HTTP API that `mcp-server` serves next to its
MCP tools. It runs one workflow: set constraints, run `optimize_basket`, see the proposal
against the index and its tracking error, then see the trades and cost of getting there from
the basket you hold (`simulate_rebalance`). Every number on screen comes from an API response;
the browser only formats it.

The API's routes and JSON shapes are in [SPECS.md §2](SPECS.md) ("HTTP API").

## Run it

Two terminals, from the repo root:

```bash
make run-api   # HTTP API on 127.0.0.1:8080 (cargo run -p mcp-server -- http)
```

```bash
pnpm -C web install   # first time only
make run-web          # Vite dev server, prints http://localhost:5173
```

Open the URL Vite prints. The dev server forwards `/api/*` to `127.0.0.1:8080`
(`web/vite.config.ts`), so the browser talks to a single origin and the API needs no CORS. If
the API is not running, the page says so ("API unavailable … is it running (make run-api)?")
instead of failing silently.

There is no production build to serve yet: the dashboard is a dev-only app until the
post-MVP phase.

## The workflow

### 1. Constraints

![The constraints form, with the agent chat panel on the right](images/dashboard-form.png)

| Field | Sent as | Default |
| --- | --- | --- |
| Min weight (%) | `constraints.min_weight`, as a fraction | 0 |
| Max weight (%) | `constraints.max_weight`, as a fraction | 100 |
| Max positions | `constraints.max_positions` (empty: no cap, LP; set: MIP) | empty |
| Transaction cost (bps) | `constraints.transaction_cost_bps` | 0 |
| Current basket | `current_basket`, one `TICKER weight%` per line (empty: none) | empty |

Weights are typed as percentages and sent as fractions. The form checks its inputs with the
engine's own rules before calling the API, and flags the field that breaks one:

- min and max weight in [0, 100]%, with min ≤ max;
- max positions a whole number, at least 1;
- a non-negative cost;
- a current basket with no duplicate ticker, summing to 100%.

Anything the engine still rejects, such as an unknown ticker, is shown with the engine's own
reason.

The optimizer always uses the whole 30-ticker universe of `us_large_cap_30`.

### 2. The proposal against the index

When the constraints are feasible, the page shows the expected tracking error from
`optimize_basket`, then the proposal against the index:

![The proposal against the index: bar chart and sortable table](images/dashboard-composition.png)

- **Bar chart:** basket weight next to index weight for every ticker in either.
- **Table:** ticker, sector, basket, index and active weight (basket − index, in percentage
  points). Click a header to sort by it, and click again to reverse.

When they are not, the page shows the engine's `infeasible_reason` instead, e.g. with a 1% max
weight and 12 positions:

> Infeasible: max_positions=12 × max_weight=0.01 = 0.12 < 1: 12 positions cannot hold the whole
> basket; raise max_positions or max_weight

### 3. Why the tracking error is what it is

![Tracking error, volatilities and active weight by sector](images/dashboard-tracking-error.png)

The panel calls `compute_tracking_error` for the proposal and shows:

- the annualized tracking error;
- the basket and index volatility, in bps;
- the active weight by sector, as a diverging bar chart (overweight to the right in blue,
  underweight to the left in red) and as a table.

**Lookback** sets `lookback_days`. Leave it empty to use the full history (252 trading days in
v0), or enter at least 2. A window longer than the history comes back as the engine's error.

### 4. What it costs to get there

![Rebalance: turnover, estimated cost and trade list](images/dashboard-rebalance.png)

With a current basket, the page also calls `simulate_rebalance` from it to the proposal, with
the same constraints, and shows:

- the turnover (`Σ |Δw| / 2`);
- the estimated cost (`transaction_cost_bps × turnover`);
- one trade per ticker whose weight changes, as a buy or sell with its size.

Without a current basket, this step is skipped.

The screenshots above come from this exact input: max weight 10%, max positions 12, 10 bps, and
a current basket of AAPL 50 / MSFT 30 / XOM 20. It gives an expected tracking error of
309.7 bps (basket volatility 851.0 bps, index 808.0 bps), 70% turnover, a 7.0 bps cost and 12
trades. The engine is deterministic, so the same input always gives these figures.

## Agent chat

The panel on the right chats with the agent (ADR 0003). Start the chat service next to the API:

```bash
make run-api         # 127.0.0.1:8080, the numbers
make run-agent-api   # 127.0.0.1:8090, the agent (needs the Azure OpenAI variables)
make run-web         # the dev server forwards /api/* and /agent/* to them
```

Each answer lists the engine tool calls behind it, with `ok` or the engine's error, so every
figure can be traced to a tool. The panel sends the whole conversation each turn; reloading the
page starts a new one. If the chat service is not running, the panel says so, and the rest of
the dashboard keeps working.

![The chat panel: an answer with its tool call, then an unknown ticker reported as the engine's error](images/dashboard-chat.png)

The screenshot was taken with a scripted model in place of Azure OpenAI (the replies are canned),
against the real engine: the tool calls and the error are the engine's.

## Develop

```bash
pnpm -C web run lint    # ESLint
pnpm -C web run build   # type-check (TypeScript 7) and bundle
pnpm -C web test        # Vitest + Testing Library, no network
make gen-types          # after changing an engine or API struct: regenerate web/src/types
```

- **Types:** the request and result types in `web/src/types` are generated from the Rust structs
  (`ts-rs`) and checked in CI; don't edit them by hand.
- **API calls:** they all go through `web/src/api/client.ts`, which returns a result instead of
  throwing. Views take an optional `client`, so tests pass a mock (`web/src/test/mockClient.ts`).
