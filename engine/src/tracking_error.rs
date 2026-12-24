//! `compute_tracking_error` (docs/SPECS.md §2, AGENTS.md contract).
//!
//! Tracking error is the annualized sample standard deviation of the daily active return
//! (basket return − index return) over the last `lookback_days` of the dataset. Daily returns
//! are weighted sums of security returns at fixed weights (a basket rebalanced daily back to its
//! weights), which is the standard ex-post estimate with constant weights.
//!
//! The active return is computed from the active weights (`basket − index`, per ticker) rather
//! than as the difference of two portfolio returns, so a basket equal to the index has active
//! weights of exactly zero and a tracking error of exactly zero, with no rounding residue.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::dataset::Dataset;
use crate::model::{Basket, ToolError};

/// Trading days per year, used to annualize daily volatilities.
pub const TRADING_DAYS_PER_YEAR: f64 = 252.0;
/// Basis points per unit (`1 bps = 0.0001`).
pub const BPS_PER_UNIT: f64 = 10_000.0;

/// Input of `compute_tracking_error`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, optional_fields))]
#[serde(deny_unknown_fields)]
pub struct TrackingErrorRequest {
    /// Benchmark index id (v0: `us_large_cap_30`).
    pub index_id: String,
    /// The basket to measure; must be fully invested.
    pub basket: Basket,
    /// Number of most recent trading days to use, at least 2. Defaults to the full history
    /// (v0: 252).
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(as = "Option<u32>"))]
    pub lookback_days: Option<usize>,
}

/// Output of `compute_tracking_error`. Figures are annualized, in basis points.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(deny_unknown_fields)]
pub struct TrackingErrorReport {
    /// Annualized standard deviation of (basket return − index return).
    pub tracking_error_bps: f64,
    /// Annualized standard deviation of the basket's own return.
    pub basket_volatility_bps: f64,
    /// Annualized standard deviation of the index's own return.
    pub index_volatility_bps: f64,
    /// Basket sector weight − index sector weight, per sector (fractions, sorted by sector).
    pub active_weight_by_sector: BTreeMap<String, f64>,
}

/// Measures how far `request.basket` drifts from the index on the dataset's return history.
///
/// Deterministic: identical inputs give an identical report.
///
/// # Errors
///
/// - [`ToolError::UnknownIndex`] if the index id is not known;
/// - [`ToolError::InvalidBasket`] if the basket is malformed (see [`Basket::validate`]);
/// - [`ToolError::UnknownTicker`] if the basket holds a ticker outside the universe;
/// - [`ToolError::InvalidConstraints`] if `lookback_days` is below 2 or longer than the history.
pub fn compute_tracking_error(
    data: &Dataset,
    request: &TrackingErrorRequest,
) -> Result<TrackingErrorReport, ToolError> {
    let index = data.index(&request.index_id)?;
    request.basket.validate()?;
    data.check_tickers(request.basket.positions.iter().map(|p| p.ticker.as_str()))?;

    let history = data.trading_days();
    let lookback = request.lookback_days.unwrap_or(history);
    if !(2..=history).contains(&lookback) {
        return Err(ToolError::InvalidConstraints {
            reason: format!(
                "lookback_days={lookback} must be between 2 and the {history} days of history"
            ),
        });
    }
    let window = history - lookback..history;

    let index_weights: BTreeMap<&str, f64> = index
        .constituents
        .iter()
        .map(|c| (c.ticker.as_str(), c.weight))
        .collect();
    let basket_weights: BTreeMap<&str, f64> = request
        .basket
        .positions
        .iter()
        .map(|p| (p.ticker.as_str(), p.weight))
        .collect();
    let mut active_weights: BTreeMap<&str, f64> = BTreeMap::new();
    for (&ticker, &weight) in &basket_weights {
        *active_weights.entry(ticker).or_insert(0.0) += weight;
    }
    for (&ticker, &weight) in &index_weights {
        *active_weights.entry(ticker).or_insert(0.0) -= weight;
    }

    let mut active_weight_by_sector = BTreeMap::new();
    for (&ticker, &active) in &active_weights {
        let sector = &data.security(ticker)?.sector;
        *active_weight_by_sector.entry(sector.clone()).or_insert(0.0) += active;
    }

    let active_returns = portfolio_returns(data, &active_weights, window.clone())?;
    let basket_returns = portfolio_returns(data, &basket_weights, window.clone())?;
    let index_returns = portfolio_returns(data, &index_weights, window)?;

    Ok(TrackingErrorReport {
        tracking_error_bps: annualized_volatility_bps(&active_returns),
        basket_volatility_bps: annualized_volatility_bps(&basket_returns),
        index_volatility_bps: annualized_volatility_bps(&index_returns),
        active_weight_by_sector,
    })
}

/// Daily returns of a fixed-weight portfolio over `window`, summing tickers in sorted order.
fn portfolio_returns(
    data: &Dataset,
    weights: &BTreeMap<&str, f64>,
    window: std::ops::Range<usize>,
) -> Result<Vec<f64>, ToolError> {
    let mut returns = vec![0.0; window.len()];
    for (&ticker, &weight) in weights {
        let series = &data.returns(ticker)?[window.clone()];
        for (day, r) in returns.iter_mut().zip(series) {
            *day += weight * r;
        }
    }
    Ok(returns)
}

/// Sample standard deviation (n − 1) of daily returns, annualized with √252, in bps.
/// Needs at least 2 observations; the caller guarantees it.
#[allow(clippy::cast_precision_loss)] // a day count is far below 2^52
fn annualized_volatility_bps(daily: &[f64]) -> f64 {
    let n = daily.len() as f64;
    let mean = daily.iter().fold(0.0, |acc, r| acc + r) / n;
    let variance = daily.iter().fold(0.0, |acc, r| acc + (r - mean).powi(2)) / (n - 1.0);
    variance.sqrt() * TRADING_DAYS_PER_YEAR.sqrt() * BPS_PER_UNIT
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dataset::INDEX_ID;
    use crate::model::BasketPosition;

    /// Two securities in two sectors, index 50/50, four days of opposite returns.
    fn toy() -> Dataset {
        Dataset::from_csv(
            "ticker,name,sector\nAAA,Alpha,Tech\nBBB,Beta,Energy\n",
            "ticker,weight\nAAA,0.5\nBBB,0.5\n",
            "day,AAA,BBB\n1,0.01,-0.01\n2,-0.01,0.01\n3,0.01,-0.01\n4,-0.01,0.01\n",
        )
        .expect("toy dataset")
    }

    fn basket(positions: &[(&str, f64)]) -> Basket {
        Basket {
            positions: positions
                .iter()
                .map(|&(ticker, weight)| BasketPosition {
                    ticker: ticker.to_owned(),
                    weight,
                })
                .collect(),
        }
    }

    fn request(b: Basket, lookback_days: Option<usize>) -> TrackingErrorRequest {
        TrackingErrorRequest {
            index_id: INDEX_ID.to_owned(),
            basket: b,
            lookback_days,
        }
    }

    fn assert_close(actual: f64, expected: f64) {
        assert!(
            (actual - expected).abs() < 1e-9,
            "expected {expected}, got {actual}"
        );
    }

    #[test]
    fn hand_checked_case() {
        // Basket 100% AAA vs index 50/50: active weights +0.5 AAA, −0.5 BBB, so the daily
        // active return is 0.5·(rA − rB) = ±0.01. Mean 0, sample variance 4·0.01²/3, so
        // TE = 0.01·√(4/3)·√252·10⁴ = 100·√336 bps. The index return is 0 every day.
        let report = compute_tracking_error(&toy(), &request(basket(&[("AAA", 1.0)]), None))
            .expect("report");
        assert_close(report.tracking_error_bps, 100.0 * 336.0_f64.sqrt());
        assert_close(report.basket_volatility_bps, 100.0 * 336.0_f64.sqrt());
        assert_close(report.index_volatility_bps, 0.0);
        assert_eq!(
            report.active_weight_by_sector,
            BTreeMap::from([("Energy".to_owned(), -0.5), ("Tech".to_owned(), 0.5)])
        );
    }

    #[test]
    fn lookback_uses_the_most_recent_days() {
        // Last 2 days: active return ±0.01, sample variance 2·0.01²/1, TE = 100·√504 bps.
        let report = compute_tracking_error(&toy(), &request(basket(&[("AAA", 1.0)]), Some(2)))
            .expect("report");
        assert_close(report.tracking_error_bps, 100.0 * 504.0_f64.sqrt());
    }

    #[test]
    fn basket_equal_to_the_index_has_zero_tracking_error() {
        let data = Dataset::builtin().expect("builtin dataset");
        let index = data.index(INDEX_ID).expect("index");
        let replica = Basket {
            positions: index
                .constituents
                .iter()
                .map(|c| BasketPosition {
                    ticker: c.ticker.clone(),
                    weight: c.weight,
                })
                .collect(),
        };
        let report = compute_tracking_error(&data, &request(replica, None)).expect("report");
        assert_eq!(report.tracking_error_bps.to_bits(), 0.0_f64.to_bits());
        assert!(report.active_weight_by_sector.values().all(|w| *w == 0.0));
        assert_eq!(report.active_weight_by_sector.len(), 10);
        assert_close(report.basket_volatility_bps, report.index_volatility_bps);
        assert!(report.index_volatility_bps > 0.0);
    }

    #[test]
    fn concentrated_basket_tracks_worse_than_a_diversified_one() {
        let data = Dataset::builtin().expect("builtin dataset");
        let one_name = compute_tracking_error(&data, &request(basket(&[("AAPL", 1.0)]), None))
            .expect("report");
        let three_sectors = compute_tracking_error(
            &data,
            &request(basket(&[("AAPL", 0.4), ("JPM", 0.3), ("XOM", 0.3)]), None),
        )
        .expect("report");
        assert!(one_name.tracking_error_bps > three_sectors.tracking_error_bps);
        assert!(three_sectors.tracking_error_bps > 0.0);
    }

    #[test]
    fn same_input_gives_the_same_report() {
        let data = Dataset::builtin().expect("builtin dataset");
        let req = request(
            basket(&[("MSFT", 0.5), ("JNJ", 0.25), ("NEE", 0.25)]),
            Some(60),
        );
        let first = compute_tracking_error(&data, &req).expect("report");
        let second = compute_tracking_error(&data, &req).expect("report");
        assert_eq!(
            serde_json::to_string(&first).expect("json"),
            serde_json::to_string(&second).expect("json")
        );
    }

    #[test]
    fn bad_inputs_return_specific_errors() {
        let data = toy();
        let unknown_index = TrackingErrorRequest {
            index_id: "sp500".to_owned(),
            ..request(basket(&[("AAA", 1.0)]), None)
        };
        assert_eq!(
            compute_tracking_error(&data, &unknown_index),
            Err(ToolError::UnknownIndex {
                index_id: "sp500".to_owned()
            })
        );
        assert_eq!(
            compute_tracking_error(&data, &request(basket(&[("ZZZ", 1.0)]), None)),
            Err(ToolError::UnknownTicker {
                ticker: "ZZZ".to_owned()
            })
        );
        assert!(matches!(
            compute_tracking_error(&data, &request(basket(&[("AAA", 0.5)]), None)),
            Err(ToolError::InvalidBasket { .. })
        ));
        for lookback in [0, 1, 5] {
            assert_eq!(
                compute_tracking_error(&data, &request(basket(&[("AAA", 1.0)]), Some(lookback))),
                Err(ToolError::InvalidConstraints {
                    reason: format!(
                        "lookback_days={lookback} must be between 2 and the 4 days of history"
                    )
                })
            );
        }
    }

    #[test]
    fn request_wire_shape() {
        let parsed: TrackingErrorRequest = serde_json::from_str(
            r#"{"index_id": "us_large_cap_30", "basket": {"positions": [{"ticker": "AAPL", "weight": 1.0}]}}"#,
        )
        .expect("deserialize");
        assert_eq!(parsed.lookback_days, None);
        assert_eq!(parsed.basket.positions[0].ticker, "AAPL");
    }
}
