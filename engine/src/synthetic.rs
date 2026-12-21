//! Deterministic synthetic daily returns for the v0 universe (docs/SPECS.md §3).
//!
//! Model, for security `i` in sector `s` on day `t`:
//!
//! ```text
//! r[i, t] = DAILY_DRIFT + SECTOR_VOL · f[s, t] + IDIOSYNCRATIC_VOL · e[i, t]
//! ```
//!
//! where `f` (one factor per sector) and `e` (noise per security) are independent standard
//! normal draws. Same-sector names are therefore correlated, different sectors are not.
//!
//! The generator is run once and its output committed as `data/returns.csv`
//! (`cargo run -p engine --bin gen-returns`). It is built to give byte-identical output on every
//! platform and every dependency version:
//! - the random source is a self-contained `SplitMix64`, not a crate whose stream may change;
//! - normals are approximated by the Irwin–Hall sum of 12 uniforms, which needs only additions,
//!   so no `ln`/`cos` whose last bit depends on the platform's math library;
//! - values are written with a fixed 8 decimals.

use std::fmt::Write as _;

use crate::model::Security;

/// Seed of the committed `data/returns.csv`.
pub const SEED: u64 = 20_261_221;
/// Number of trading days in the committed history (one year).
pub const TRADING_DAYS: usize = 252;

/// Daily drift shared by every security (≈ 7.6% a year).
const DAILY_DRIFT: f64 = 0.0003;
/// Daily volatility of each sector factor (≈ 16% a year).
const SECTOR_VOL: f64 = 0.010;
/// Daily volatility of each security's own noise (≈ 19% a year).
const IDIOSYNCRATIC_VOL: f64 = 0.012;

/// `SplitMix64` (Steele, Lea, Flood 2014): tiny, fast and fully specified, so its stream
/// never changes.
struct SplitMix64(u64);

impl SplitMix64 {
    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform in `[0, 1)`, from the top 53 bits.
    #[allow(clippy::cast_precision_loss)] // a value below 2^53 converts to f64 exactly
    fn next_unit(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1_u64 << 53) as f64
    }

    /// Approximately standard normal: Irwin–Hall sum of 12 uniforms, minus 6.
    fn next_standard_normal(&mut self) -> f64 {
        (0..12).fold(0.0, |acc, _| acc + self.next_unit()) - 6.0
    }
}

/// Generates the returns CSV for `securities`: a `day` column (1-based), then one column per
/// security in the given order, `days` rows of daily returns with 8 decimals.
///
/// Identical inputs give a byte-identical string.
#[must_use]
pub fn generate_returns_csv(securities: &[Security], seed: u64, days: usize) -> String {
    // Sectors in order of first appearance, and each security's sector slot.
    let mut sectors: Vec<&str> = Vec::new();
    let sector_of: Vec<usize> = securities
        .iter()
        .map(|security| {
            if let Some(slot) = sectors.iter().position(|s| *s == security.sector) {
                slot
            } else {
                sectors.push(&security.sector);
                sectors.len() - 1
            }
        })
        .collect();

    let mut rng = SplitMix64(seed);
    let mut csv = String::from("day");
    for security in securities {
        csv.push(',');
        csv.push_str(&security.ticker);
    }
    csv.push('\n');

    let mut factors = vec![0.0; sectors.len()];
    for day in 1..=days {
        for factor in &mut factors {
            *factor = rng.next_standard_normal();
        }
        let _ = write!(csv, "{day}");
        for &sector in &sector_of {
            let r = DAILY_DRIFT
                + SECTOR_VOL * factors[sector]
                + IDIOSYNCRATIC_VOL * rng.next_standard_normal();
            let formatted = format!("{r:.8}");
            csv.push(',');
            // A tiny negative value rounds to "-0.00000000": write it as plain zero.
            csv.push_str(if formatted == "-0.00000000" {
                "0.00000000"
            } else {
                &formatted
            });
        }
        csv.push('\n');
    }
    csv
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dataset::{self, Dataset};

    fn builtin_securities() -> Vec<Security> {
        dataset::parse_securities(dataset::BUILTIN_SECURITIES_CSV).expect("builtin securities")
    }

    #[test]
    fn committed_returns_match_the_generator_byte_for_byte() {
        let generated = generate_returns_csv(&builtin_securities(), SEED, TRADING_DAYS);
        assert!(
            generated == dataset::BUILTIN_RETURNS_CSV,
            "data/returns.csv is stale: run `cargo run -p engine --bin gen-returns`"
        );
    }

    #[test]
    fn same_seed_gives_the_same_output() {
        let securities = builtin_securities();
        assert_eq!(
            generate_returns_csv(&securities, 7, 20),
            generate_returns_csv(&securities, 7, 20)
        );
        assert_ne!(
            generate_returns_csv(&securities, 7, 20),
            generate_returns_csv(&securities, 8, 20)
        );
    }

    #[test]
    fn layout_is_a_day_column_then_one_column_per_security() {
        let securities = builtin_securities();
        let csv = generate_returns_csv(&securities[..2], 1, 3);
        let lines: Vec<&str> = csv.lines().collect();
        assert_eq!(lines.len(), 4);
        assert_eq!(lines[0], "day,AAPL,MSFT");
        assert!(lines[3].starts_with("3,"));
        assert_eq!(lines[1].split(',').count(), 3);
    }

    fn correlation(a: &[f64], b: &[f64]) -> f64 {
        #[allow(clippy::cast_precision_loss)]
        let n = a.len() as f64;
        let mean_a = a.iter().sum::<f64>() / n;
        let mean_b = b.iter().sum::<f64>() / n;
        let cov: f64 = a
            .iter()
            .zip(b)
            .map(|(x, y)| (x - mean_a) * (y - mean_b))
            .sum();
        let var_a: f64 = a.iter().map(|x| (x - mean_a).powi(2)).sum();
        let var_b: f64 = b.iter().map(|y| (y - mean_b).powi(2)).sum();
        cov / (var_a * var_b).sqrt()
    }

    #[test]
    fn same_sector_names_are_more_correlated_than_cross_sector_names() {
        let data = Dataset::builtin().expect("builtin dataset");
        let aapl = data.returns("AAPL").expect("AAPL");
        let msft = data.returns("MSFT").expect("MSFT");
        let xom = data.returns("XOM").expect("XOM");
        // Model value: 0.01² / (0.01² + 0.012²) ≈ 0.41 within a sector, 0 across sectors.
        assert!(correlation(aapl, msft) > 0.25);
        assert!(correlation(aapl, xom).abs() < 0.2);
    }
}
