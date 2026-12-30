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

## 0003: The dashboard reaches the agent through a small stateless chat service

(0002, on the Docker images, is in its own pull request; the number is kept for it.)

**Context.** The dashboard has a chat panel, but the agent only runs as a terminal chat. The
browser cannot hold the Azure OpenAI key, and the agent is Python (LangChain) while the API is
Rust. Something has to sit between the panel and the agent.

**Decision.**
- A small **FastAPI** service in `src/agent` (`agent.server`) runs the same agent as
  `make run-agent`: same system prompt, same three tools over one `mcp-server` child process.
- `POST /chat` is **stateless**: the browser sends the conversation (user and assistant text)
  and gets back the reply and the tool calls of that turn. The server keeps no session.
- **One response per turn**, no streaming in v1. The panel shows the tool calls once the turn
  is done.
- The service binds `127.0.0.1` by default. The dashboard reaches it at `/agent/*` through the
  same proxy as `/api/*` (Vite in development, nginx in Docker), so there is still one origin
  and no CORS.

**Consequences.**
- No key in the browser; the key stays where it already is (the environment of the agent).
- Stateless turns fit the contract: the agent re-checks numbers with the tools after any change
  instead of trusting an earlier figure, and a restart loses nothing. The cost is that tool
  results from earlier turns are not resent: a follow-up question calls the tools again.
- One more process to run (`make run-agent-api`), and one more service in Docker.
- Turns are serialized on the one `mcp-server` session; fine for one user on one machine.

**Alternatives considered.**
- *A proxy through axum (Rust) to the Python agent.* Still needs a Python HTTP endpoint behind
  it, and adds an LLM concern to the engine's server crate.
- *The agent in the browser* (LangChain.js and a WASM or HTTP engine). Rejected: the Azure key
  would be in the browser.
- *Server-side sessions.* Hidden state, lost on restart, and nothing the contract needs.
- *Streaming the turn (SSE).* Better feedback on long turns; left for later, the response
  format leaves room for it.
