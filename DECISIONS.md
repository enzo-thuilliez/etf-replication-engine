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

## 0004: release-please bumps the versions; the hand-written CHANGELOG stays

(0002 and 0003 are in their own pull requests; the numbers are kept for them.)

**Context.** The repository follows conventional commits and squash merges, and every PR adds a
hand-written bullet under `Unreleased` in CHANGELOG.md. Nothing tags releases yet, and the
version lives in five files (`Cargo.toml`, `Cargo.lock`, `pyproject.toml`, `uv.lock`,
`web/package.json`). The image publishing workflow starts on `vX.Y.Z` tags.

**Decision.**
- release-please with one root package (`simple` release type), tags `vX.Y.Z` without a
  component, minor bumps for breaking changes before 1.0.
- It bumps the five files through `extra-files`, the lockfile entries included, so `--locked`
  builds keep passing.
- `skip-changelog`: it does not write CHANGELOG.md. At release time the `Unreleased` section is
  renamed to the version in the release PR (docs/releasing.md).
- An optional `RELEASE_PLEASE_TOKEN` secret, because a PR or tag made with `GITHUB_TOKEN`
  starts no workflow.

**Consequences.**
- Versions and tags follow the commit history with no manual bump, and a tag publishes the
  images.
- The CHANGELOG keeps its reviewed, human bullets instead of a list of commit subjects. The cost
  is one manual edit per release.
- Without the token, the release PR has no CI and cannot meet the `main` ruleset.

**Alternatives considered.**
- *Let release-please write CHANGELOG.md* and drop the hand-written bullets. Less work per PR,
  but the notes become commit subjects, and it changes the PR rules in AGENTS.md and
  CONTRIBUTING.md.
- *The `rust` release type.* It handles the Cargo workspace but not the Python and web
  versions, and needs a package per crate.
- *Manual tags.* Simple, but versions drift between the five files.
