//! `simulate_rebalance` (docs/SPECS.md §2).
//!
//! Turns a current and a target basket into the trades between them, the turnover and the
//! flat-rate cost. Nothing is re-optimized and nothing is executed: it is a read-only estimate
//! (AGENTS.md principle #4).
//!
//! - one trade per ticker whose weight changes, a ticker missing from one basket counting as
//!   weight 0 there;
//! - `turnover = Σ |target − current| / 2`, in `[0, 1]` (the one-sided turnover: buying 10% of
//!   new names funded by selling 10% of old ones is a turnover of 10%);
//! - `total_cost_bps = transaction_cost_bps × turnover`.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::dataset::Dataset;
use crate::model::{Basket, Constraints, ToolError, Trade, TradeDirection, ZERO_WEIGHT_TOLERANCE};

/// Input of `simulate_rebalance`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, optional_fields))]
#[serde(deny_unknown_fields)]
pub struct RebalanceRequest {
    /// The basket held today.
    pub current_basket: Basket,
    /// The basket to move to, typically the `basket` of a prior `optimize_basket` call.
    pub target_basket: Basket,
    /// Only `transaction_cost_bps` is used; the other fields are ignored. Defaults to no cost.
    #[serde(default)]
    pub constraints: Constraints,
}

/// Output of `simulate_rebalance`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(deny_unknown_fields)]
pub struct RebalanceResult {
    /// One trade per ticker whose weight changes, sorted by ticker.
    pub trades: Vec<Trade>,
    /// `transaction_cost_bps × turnover`, in bps of the basket's value.
    pub total_cost_bps: f64,
    /// `Σ |target − current| / 2`, in `[0, 1]`.
    pub turnover: f64,
}

/// Computes the trades, turnover and cost of moving from the current to the target basket.
///
/// Weight changes of at most [`ZERO_WEIGHT_TOLERANCE`] (solver noise) produce no trade and
/// count for nothing in the turnover. Deterministic: trades are sorted by ticker.
///
/// # Errors
///
/// - [`ToolError::InvalidConstraints`] if `transaction_cost_bps` is negative or not finite;
/// - [`ToolError::InvalidBasket`] if either basket is malformed (see [`Basket::validate`]);
/// - [`ToolError::UnknownTicker`] if either basket holds a ticker outside the universe.
pub fn simulate_rebalance(
    data: &Dataset,
    request: &RebalanceRequest,
) -> Result<RebalanceResult, ToolError> {
    let transaction_cost_bps = request.constraints.transaction_cost_bps;
    Constraints {
        transaction_cost_bps,
        ..Constraints::default()
    }
    .validate()?;
    for basket in [&request.current_basket, &request.target_basket] {
        basket.validate()?;
        data.check_tickers(basket.positions.iter().map(|p| p.ticker.as_str()))?;
    }

    let mut deltas: BTreeMap<&str, f64> = BTreeMap::new();
    for position in &request.target_basket.positions {
        *deltas.entry(position.ticker.as_str()).or_insert(0.0) += position.weight;
    }
    for position in &request.current_basket.positions {
        *deltas.entry(position.ticker.as_str()).or_insert(0.0) -= position.weight;
    }

    let trades: Vec<Trade> = deltas
        .into_iter()
        .filter(|(_, delta)| delta.abs() > ZERO_WEIGHT_TOLERANCE)
        .map(|(ticker, delta)| Trade {
            ticker: ticker.to_owned(),
            direction: if delta > 0.0 {
                TradeDirection::Buy
            } else {
                TradeDirection::Sell
            },
            delta_weight: delta.abs(),
        })
        .collect();
    let turnover = trades.iter().fold(0.0, |acc, t| acc + t.delta_weight) / 2.0;

    Ok(RebalanceResult {
        trades,
        total_cost_bps: transaction_cost_bps * turnover,
        turnover,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::BasketPosition;

    fn toy() -> Dataset {
        Dataset::from_csv(
            "ticker,name,sector\nAAA,Alpha,Tech\nBBB,Beta,Energy\nCCC,Gamma,Utilities\n",
            "ticker,weight\nAAA,0.5\nBBB,0.3\nCCC,0.2\n",
            "day,AAA,BBB,CCC\n1,0.01,-0.01,0.0\n2,-0.02,0.01,0.0\n",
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

    fn request(current: Basket, target: Basket, transaction_cost_bps: f64) -> RebalanceRequest {
        RebalanceRequest {
            current_basket: current,
            target_basket: target,
            constraints: Constraints {
                transaction_cost_bps,
                ..Constraints::default()
            },
        }
    }

    fn trade(
        ticker: &str,
        direction: TradeDirection,
        delta_weight: f64,
    ) -> (String, TradeDirection, f64) {
        (ticker.to_owned(), direction, delta_weight)
    }

    fn summary(result: &RebalanceResult) -> Vec<(String, TradeDirection, f64)> {
        result
            .trades
            .iter()
            .map(|t| {
                (
                    t.ticker.clone(),
                    t.direction,
                    (t.delta_weight * 1e9).round() / 1e9,
                )
            })
            .collect()
    }

    fn assert_close(actual: f64, expected: f64) {
        assert!(
            (actual - expected).abs() < 1e-12,
            "expected {expected}, got {actual}"
        );
    }

    #[test]
    fn hand_computed_case() {
        // A 0.5 → 0.3 (sell 0.2), B 0.5 → 0.2 (sell 0.3), C absent → 0.5 (buy 0.5).
        // Σ|Δ| = 1.0, turnover = 0.5, cost at 10 bps = 5 bps.
        let result = simulate_rebalance(
            &toy(),
            &request(
                basket(&[("AAA", 0.5), ("BBB", 0.5)]),
                basket(&[("CCC", 0.5), ("AAA", 0.3), ("BBB", 0.2)]),
                10.0,
            ),
        )
        .expect("result");
        assert_eq!(
            summary(&result),
            vec![
                trade("AAA", TradeDirection::Sell, 0.2),
                trade("BBB", TradeDirection::Sell, 0.3),
                trade("CCC", TradeDirection::Buy, 0.5),
            ]
        );
        assert_close(result.turnover, 0.5);
        assert_close(result.total_cost_bps, 5.0);
    }

    #[test]
    fn full_switch_is_a_turnover_of_one() {
        // Selling everything held to buy names not held: turnover 1, cost = the full rate.
        let result = simulate_rebalance(
            &toy(),
            &request(
                basket(&[("AAA", 1.0)]),
                basket(&[("BBB", 0.6), ("CCC", 0.4)]),
                7.5,
            ),
        )
        .expect("result");
        assert_eq!(result.trades.len(), 3);
        assert_close(result.turnover, 1.0);
        assert_close(result.total_cost_bps, 7.5);
    }

    #[test]
    fn identical_baskets_need_no_trade() {
        let b = basket(&[("AAA", 0.7), ("CCC", 0.3)]);
        let result = simulate_rebalance(&toy(), &request(b.clone(), b, 10.0)).expect("result");
        assert_eq!(result.trades, Vec::<Trade>::new());
        assert_eq!(result.turnover.to_bits(), 0.0_f64.to_bits());
        assert_eq!(result.total_cost_bps.to_bits(), 0.0_f64.to_bits());
    }

    #[test]
    fn solver_noise_is_not_a_trade() {
        let result = simulate_rebalance(
            &toy(),
            &request(
                basket(&[("AAA", 0.5), ("BBB", 0.5)]),
                basket(&[("AAA", 0.5 + 1e-12), ("BBB", 0.5 - 1e-12)]),
                10.0,
            ),
        )
        .expect("result");
        assert_eq!(result.trades, Vec::<Trade>::new());
    }

    #[test]
    fn default_constraints_mean_no_cost() {
        let parsed: RebalanceRequest = serde_json::from_str(
            r#"{"current_basket": {"positions": [{"ticker": "AAA", "weight": 1.0}]},
                "target_basket": {"positions": [{"ticker": "BBB", "weight": 1.0}]}}"#,
        )
        .expect("deserialize");
        let result = simulate_rebalance(&toy(), &parsed).expect("result");
        assert_close(result.turnover, 1.0);
        assert_eq!(result.total_cost_bps.to_bits(), 0.0_f64.to_bits());
    }

    #[test]
    fn other_constraint_fields_are_ignored() {
        let mut req = request(basket(&[("AAA", 1.0)]), basket(&[("BBB", 1.0)]), 5.0);
        req.constraints.max_weight = 0.1;
        req.constraints.max_positions = Some(0);
        let result = simulate_rebalance(&toy(), &req).expect("result");
        assert_close(result.total_cost_bps, 5.0);
    }

    #[test]
    fn bad_inputs_return_specific_errors() {
        let data = toy();
        let ok = basket(&[("AAA", 1.0)]);
        assert_eq!(
            simulate_rebalance(&data, &request(ok.clone(), basket(&[("ZZZ", 1.0)]), 0.0)),
            Err(ToolError::UnknownTicker {
                ticker: "ZZZ".to_owned()
            })
        );
        assert!(matches!(
            simulate_rebalance(&data, &request(basket(&[("AAA", 0.4)]), ok.clone(), 0.0)),
            Err(ToolError::InvalidBasket { .. })
        ));
        assert_eq!(
            simulate_rebalance(&data, &request(ok.clone(), ok, -1.0)),
            Err(ToolError::InvalidConstraints {
                reason: "transaction_cost_bps=-1 must be a non-negative number".to_owned()
            })
        );
    }

    #[test]
    #[cfg(feature = "solver")]
    fn chains_with_optimize_basket() {
        // The AGENTS.md chain: optimize, then cost the move from what is held.
        let data = Dataset::builtin().expect("builtin dataset");
        let target = crate::optimize::optimize_basket(
            &data,
            &crate::optimize::OptimizeRequest {
                index_id: crate::dataset::INDEX_ID.to_owned(),
                universe: None,
                constraints: Constraints::default(),
                current_basket: None,
            },
        )
        .expect("optimize")
        .basket
        .expect("feasible");
        let held = basket(&[("AAPL", 0.5), ("XOM", 0.5)]);
        let result = simulate_rebalance(&data, &request(held, target, 10.0)).expect("result");
        assert_eq!(result.trades.len(), 30);
        // AAPL 0.5 → 0.12 and XOM 0.5 → 0.033 are sells; the other 28 names are buys.
        let sells: Vec<&str> = result
            .trades
            .iter()
            .filter(|t| t.direction == TradeDirection::Sell)
            .map(|t| t.ticker.as_str())
            .collect();
        assert_eq!(sells, vec!["AAPL", "XOM"]);
        assert!((result.turnover - (0.38 + 0.467)).abs() < 1e-7);
    }
}
