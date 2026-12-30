# Decisions

Short architecture decision records. Add new entries at the bottom; never rewrite accepted
ones, supersede them instead.

## 0001: Break L1 ties in `optimize_basket` with a piecewise-linear `ε·Σd²`

- **Date:** 2026-12-21
- **Status:** accepted
- **Issue:** #39

**Context.** `optimize_basket` minimizes the L1 proxy `Σ|w_i − index_i|` (docs/SPECS.md §4). When
a weight bound or `max_positions` binds, many baskets share the optimal L1 value: weight capped
away from one name can go to any other name at the same cost. A simplex solver returns one
vertex, which piles that weight on a single name. With `max_weight=0.08`, HiGHS put 0.08 on COP
(index weight 0.012), for a real tracking error of 268 bps. The answer was deterministic but
arbitrary.

**Decision.** Add a secondary term `ε · Σ d_i²` (`d_i` the absolute deviation from the index
weight, `ε = 1e-3`). `d_i²` is approximated by a convex piecewise-linear function: 40 pieces of
width 0.0025 (up to a deviation of 0.1) plus an unbounded last piece, piece `k` costing
`(2k − 1) · 0.0025` per unit. The problem stays an LP, or a MIP with `max_positions`. The marginal
cost of the term stays far below 1, so it never trades a higher L1 value for a lower secondary
cost. It only chooses among the L1-optimal baskets, the one with the most even deviations.

**Consequences.**
- On the builtin data the real tracking error falls in every degenerate case: `max_weight=0.08`
  268 → 214 bps, `0.05` 476 → 420 bps, `max_positions=10` 788 → 366 bps, `20` 321 → 123 bps.
- The L1 value at the optimum is unchanged (tested on six constraint sets).
- 41 extra continuous variables per security: an LP solve stays at a few ms, a MIP solve under
  100 ms on 30 names.
- Even spreading is within one piece width (0.0025) of the exact quadratic split.

**Alternatives considered.**
- *`ε × max deviation` (minimax).* Proposed in #39, rejected: the largest deviation is often set
  by a capped name (AAPL at 0.04 below its weight), so every split of the excess under that level
  ties again and the pile-up stays.
- *Deviation relative to the index weight (`ε · Σ d_i / index_i`).* Still linear, so still a
  vertex: it fills the largest names first instead of spreading.
- *A second, lexicographic solve fixing the L1 value.* Exact, but twice the solves and a
  tolerance on the fixed value, for no practical gain over a small `ε`.
- *A true quadratic term.* Needs a QP/MIQP solver path through `good_lp`; out of the v0 LP/MIP
  scope (SPECS §4).

## 0002: Docker images: nginx in front of the dashboard, the server bundled in the agent

**Context.** Phase 5 makes the project runnable with Docker. Three questions had more than one
reasonable answer: how the dashboard reaches the API outside Vite's dev server, how the API is
exposed when it has no auth, and how the agent, which starts `mcp-server` itself over stdio,
gets a server in a container.

**Decision.**
- The dashboard's build is served by **nginx**, which forwards `/api/*` to the API with the
  prefix stripped, exactly as the Vite dev proxy does. The app keeps one origin and the API
  keeps no CORS.
- `mcp-server http` gains **`--host`** (default `127.0.0.1`). The container passes `0.0.0.0`,
  and compose publishes every port on the host's **`127.0.0.1` only**.
- The **agent image carries its own `mcp-server` binary** and keeps the stdio transport. It does
  not talk to the `api` service.

**Consequences.**
- No change to the app, the API routes or the agent code: Docker only packages what runs
  locally.
- Nothing is reachable from another machine without editing `docker-compose.yml` on purpose.
- The HiGHS build is repeated in the agent's Dockerfile (one stage each, no shared base image),
  and the agent image is larger (489 MB, mostly the Python dependencies).

**Alternatives considered.**
- *axum serving the static files.* One container fewer, but it mixes the dashboard into the
  engine's server crate, which AGENTS.md keeps free of front-end concerns.
- *CORS on the API and the dashboard calling it directly.* Needs a configurable API URL in the
  build and an allowed origin, for no gain on one machine.
- *The agent calling the `api` service over HTTP or MCP-over-HTTP.* Changes the agent's
  transport and adds a dependency between services; stdio keeps it identical to
  `make run-agent`.
