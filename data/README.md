# v0 dataset

Static data for the v0 engine (docs/SPECS.md §3). The files are compiled into the `engine`
crate (`engine/src/dataset.rs`), so tools never read the disk or the network.

| File | Content |
| --- | --- |
| `securities.csv` | 30 large-cap US equities: `ticker,name,sector`, 10 GICS-style sectors, 3 names each. |
| `index_us_large_cap_30.csv` | The `us_large_cap_30` index: `ticker,weight`, weights summing to 1.0. |
| `returns.csv` | 252 days of synthetic daily returns: `day`, then one column per ticker. |

## Not real or licensed data

- **Index weights are illustrative.** They are hand-picked to look like a plausible large-cap
  benchmark subset (technology-heavy, small utilities). They are not taken from, and do not
  claim to be, any S&P, MSCI or other index provider file.
- **Returns are synthetic.** They come from a one-factor model (one factor per sector plus noise
  per security) with a fixed seed, not from real prices. Same-sector names are correlated,
  different sectors are not. See `engine/src/synthetic.rs` for the parameters.

## Regenerating `returns.csv`

```sh
cargo run -p engine --bin gen-returns
```

The output is byte-identical for a given seed on every platform, and the test
`committed_returns_match_the_generator_byte_for_byte` fails if the committed file is stale (for
example after editing `securities.csv`). Commit the regenerated file with the change that caused
it.
