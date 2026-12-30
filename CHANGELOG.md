# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this
project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- Contribution workflow: issue/PR templates, CONTRIBUTING, CHANGELOG, DECISIONS, Claude Code
  permissions.
- Repo tooling aligned with my other repos: SHA-pinned actions, `ci-pass`, cargo-deny, clippy
  pedantic, PR-title lint, gitleaks, Dependabot, issue forms and labels as code.
- Claude Code hooks (secret protection, checks after each edit) and a dev container, from
  my-starter-kit v0.3.
- Tooling from my-starter-kit v0.5: OpenSSF Scorecard, dependency review, zizmor, the `main`
  ruleset as a file, a shared `.agents/skills` folder, `.gitattributes` and `make check`.
- Engine v0 data model (`engine/src/model.rs`): shared types, constraint and basket validation,
  and one `ToolError` shape for every tool.
- v0 dataset: 30-ticker universe, illustrative `us_large_cap_30` index and a reproducible
  synthetic return history, loaded by `engine::Dataset`.
- `compute_tracking_error`: annualized tracking error and volatilities in bps, with active
  weight by sector.
- `optimize_basket`: L1 tracking proxy with an optional flat trading cost, solved as an LP with
  `good_lp` + HiGHS, with infeasibility reasons naming the binding constraint.
- `simulate_rebalance`: trade list, turnover and flat-rate cost between two baskets.
- `optimize_basket` cardinality: `max_positions` solved as a MIP, the LP path unchanged without it.
- `optimize_basket` tie-break: capped weight is spread evenly instead of piling on one name,
  with the same L1 value and a lower tracking error.
- MCP server: `optimize_basket`, `compute_tracking_error` and `simulate_rebalance` over stdio
  (`rmcp`), with structured results and structured tool errors.
- HTTP API (`mcp-server http`, `make run-api`): the same three operations as `POST` routes on
  `127.0.0.1`, for the dashboard.
- `docs/mcp-usage.md`: calling the tools from MCP Inspector and Claude Desktop (WSL), with one
  real example call per tool.
- Web toolchain on React 19, Vite 8, TypeScript 7 and ESLint 10, with Vitest and Testing Library
  run in CI.
- TypeScript types generated from the engine structs with `ts-rs` into `web/src/types`
  (`make gen-types`), checked in CI.
- HTTP API: read-only `GET /indices/{id}` and `GET /securities` routes, and JSON bodies with a
  `kind` for every error.
- Dashboard API client: typed calls through the Vite dev proxy (`/api`), with tool, request and
  "API unavailable" errors told apart.
- Dashboard basket composition view: basket vs index weights in a sortable table and a bar chart.
- Dashboard tracking error panel: TE and volatilities from `compute_tracking_error`, a lookback
  control, and active weight by sector as a diverging bar chart.
- Dashboard optimize workflow: constraints form, `optimize_basket` proposal with its composition
  and tracking error, and the trades and cost of `simulate_rebalance` from a current basket.
- Dashboard agent chat panel: a collapsible, disabled shell beside the workflow, wired in Phase 3.
- `docs/dashboard.md`: running and using the dashboard, with screenshots; `docs/architecture.md`
  filled in with the components and data flow.
- `GET /indices/{id}` returns `history_days`, and the dashboard's lookback input uses it as its
  upper bound.
- Dashboard end-to-end test (Playwright, real API and dev server) run in CI.
- Dashboard stylesheet with light and dark modes, and charts that follow their column's width.
- Dashboard e2e test: checks the lookback bound from `history_days` and a shorter lookback.
- Agent package: LangChain, Azure OpenAI and MCP dependencies, with its configuration read from
  environment variables only.
- Agent MCP client: the three engine tools loaded from `mcp-server` over stdio, with engine
  errors returned to the model as data.
- Agent: a LangChain tool-calling agent on Azure OpenAI whose instructions encode the AGENTS.md
  behavior contract.
- Offline agent scenario tests: chaining, infeasible constraints and unknown tickers run
  against the real engine with a fake model.
- `make run-agent`: a terminal chat with the agent that shows each tool call as it happens.
- Agent usage guide (`docs/agent.md`), and AGENTS.md and the README status updated for Phase 3.
- The agent in the architecture overview (`docs/architecture.md`): its place in the diagram
  and the data flow of one agent turn.
- Golden eval scenarios (19 cases from the AGENTS.md contract), replayed against the real engine
  in tests.
- Deterministic eval harness: tool correctness, argument match, grounded numbers, surfaced errors
  and clarifying questions, with JSON and Markdown reports.
- `make eval`: runs the configured Azure model on the golden scenarios and writes the score report
  under `eval/reports/`.
- Manual **Eval** workflow: scores the agent on GitHub with the Azure secrets and uploads the report.
- `mcp-server http --host ADDR`: choose the HTTP bind address (default `127.0.0.1`), for
  containers.
- `mcp-server/Dockerfile`: the HTTP API (and MCP over stdio) as a small non-root image with a
  healthcheck.
- `src/agent/Dockerfile`: the terminal agent with `mcp-server` bundled, Azure settings from the
  environment only.
- `docker-compose.yml` turned on: API and dashboard on `127.0.0.1` (`make docker-up`), the agent
  with `make docker-agent`.
- `web/Dockerfile`: the dashboard's production build served by unprivileged nginx, with `/api`
  forwarded to the HTTP API as in dev.
- CI builds the three Docker images (hadolint, no push) and validates `docker-compose.yml`;
  Dependabot bumps the base images.
- Docker docs: README "Run with Docker", `docs/deployment.md`, and ADR 0002 on the image design.
- Agent chat service: `POST /chat` (stateless, reply plus the tool calls of the turn) with
  FastAPI; `make run-agent-api`.
- `agent-api` compose service: the chat service behind the dashboard, through nginx `/agent/*`.

### Changed

- CI: docs built with warnings denied, README diagram check, and an optional agent PR review.
- README architecture diagram linked to the code with `%% node: path` comments.
- Roadmap: one GitHub milestone per phase (deliverables in its description) instead of
  `ROADMAP.md`.
- `docs/dashboard.md` screenshots retaken with the dashboard styling.

### Fixed

- Dashboard: the lookback placeholder, "Full history (252 days)", is no longer cut off.

### Security

- Web lockfile: `cross-spawn` 7.1.2 (Windows command injection advisories, dev dependency of
  ESLint).
