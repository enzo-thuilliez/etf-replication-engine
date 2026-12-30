//! Shared v0 data model (docs/SPECS.md §1).
//!
//! These types are the vocabulary of every tool: the engine functions take and return them, and
//! `mcp-server` serializes them as-is, so the Rust shape and the JSON wire shape are the same.
//!
//! Units, everywhere: weights are fractions in `[0, 1]` (not percent); tracking error,
//! volatility and cost figures are in basis points (`1 bps = 0.0001`).

use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// How far a basket's weights may sum away from `1.0` and still count as fully invested.
pub const WEIGHT_SUM_TOLERANCE: f64 = 1e-6;

/// Weights (or weight changes) at or below this are solver noise: reported as 0, no trade.
pub const ZERO_WEIGHT_TOLERANCE: f64 = 1e-9;

/// A single tradable security in the v0 universe.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(deny_unknown_fields)]
pub struct Security {
    /// Exchange ticker, e.g. `AAPL`.
    pub ticker: String,
    /// Company name.
    pub name: String,
    /// GICS-style sector, e.g. `Information Technology`.
    pub sector: String,
}

/// One constituent of a benchmark index, with its index weight.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(deny_unknown_fields)]
pub struct IndexConstituent {
    /// Ticker of the constituent; must exist in the universe.
    pub ticker: String,
    /// Fraction of the index, in `[0, 1]`. Constituent weights sum to `1.0` across an [`Index`].
    pub weight: f64,
}

/// A benchmark index: a fixed, named set of weighted constituents.
///
/// v0 ships exactly one static index, `us_large_cap_30` (docs/SPECS.md §3).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(deny_unknown_fields)]
pub struct Index {
    /// Stable identifier used by the tools, e.g. `us_large_cap_30`.
    pub id: String,
    /// Human-readable name.
    pub name: String,
    /// Weighted constituents.
    pub constituents: Vec<IndexConstituent>,
}

/// One position in a basket.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(deny_unknown_fields)]
pub struct BasketPosition {
    /// Ticker of the held security.
    pub ticker: String,
    /// Fraction of the basket, in `[0, 1]`.
    pub weight: f64,
}

/// A candidate or held basket: a set of weighted positions.
///
/// It does not have to hold every index constituent: that is the point of optimized
/// (sampling) replication, see PROJECT.md §1.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(deny_unknown_fields)]
pub struct Basket {
    /// The positions, at most one per ticker.
    pub positions: Vec<BasketPosition>,
}

impl Basket {
    /// Checks that the basket is a well-formed, fully invested set of long positions.
    ///
    /// Rules: every weight is finite and in `[0, 1]`, no ticker appears twice, and the weights
    /// sum to `1.0` within [`WEIGHT_SUM_TOLERANCE`]. Whether each ticker exists in the universe
    /// is checked against the dataset, not here.
    ///
    /// # Errors
    ///
    /// [`ToolError::InvalidBasket`] naming the first rule the basket breaks.
    pub fn validate(&self) -> Result<(), ToolError> {
        let mut seen = HashSet::with_capacity(self.positions.len());
        for position in &self.positions {
            if !position.weight.is_finite() || !(0.0..=1.0).contains(&position.weight) {
                return Err(ToolError::InvalidBasket {
                    reason: format!(
                        "weight of {} is {}, expected a fraction in [0, 1]",
                        position.ticker, position.weight
                    ),
                });
            }
            if !seen.insert(position.ticker.as_str()) {
                return Err(ToolError::InvalidBasket {
                    reason: format!("ticker {} appears more than once", position.ticker),
                });
            }
        }
        let total = self.positions.iter().fold(0.0, |acc, p| acc + p.weight);
        if (total - 1.0).abs() > WEIGHT_SUM_TOLERANCE {
            return Err(ToolError::InvalidBasket {
                reason: format!("weights sum to {total}, expected 1.0 (fully invested)"),
            });
        }
        Ok(())
    }
}

/// Constraints for `optimize_basket` and `simulate_rebalance`.
///
/// Every field is optional on the wire; a missing field takes its [`Default`] value.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(default, deny_unknown_fields)]
pub struct Constraints {
    /// Per-position lower bound, in `[0, 1]`. Applies to any security included in the basket
    /// (a security not included is at weight 0, regardless of this bound).
    pub min_weight: f64,
    /// Per-position upper bound, in `[0, 1]`.
    pub max_weight: f64,
    /// Maximum number of non-zero positions. `None` means unconstrained. Setting it turns the
    /// solve from an LP into a MIP (docs/SPECS.md §4).
    #[cfg_attr(feature = "ts", ts(as = "Option<u32>"))]
    pub max_positions: Option<usize>,
    /// Flat transaction cost per unit of notional traded, in basis points.
    pub transaction_cost_bps: f64,
}

impl Default for Constraints {
    /// The docs/SPECS.md §2 defaults: no bounds, no cardinality cap, no cost.
    fn default() -> Self {
        Self {
            min_weight: 0.0,
            max_weight: 1.0,
            max_positions: None,
            transaction_cost_bps: 0.0,
        }
    }
}

impl Constraints {
    /// Checks that the constraint values are coherent on their own.
    ///
    /// Rules: `0 ≤ min_weight ≤ max_weight ≤ 1`, `transaction_cost_bps ≥ 0`, all finite, and
    /// `max_positions ≥ 1` when set. Feasibility against a given universe (e.g.
    /// `max_weight × n < 1`) is the optimizer's job and is reported as
    /// [`ToolError::Infeasible`], not here.
    ///
    /// # Errors
    ///
    /// [`ToolError::InvalidConstraints`] naming the first rule the constraints break.
    pub fn validate(&self) -> Result<(), ToolError> {
        let invalid = |reason: String| Err(ToolError::InvalidConstraints { reason });
        if !self.min_weight.is_finite() || !(0.0..=1.0).contains(&self.min_weight) {
            return invalid(format!("min_weight={} must be in [0, 1]", self.min_weight));
        }
        if !self.max_weight.is_finite() || !(0.0..=1.0).contains(&self.max_weight) {
            return invalid(format!("max_weight={} must be in [0, 1]", self.max_weight));
        }
        if self.min_weight > self.max_weight {
            return invalid(format!(
                "min_weight={} is greater than max_weight={}",
                self.min_weight, self.max_weight
            ));
        }
        if !self.transaction_cost_bps.is_finite() || self.transaction_cost_bps < 0.0 {
            return invalid(format!(
                "transaction_cost_bps={} must be a non-negative number",
                self.transaction_cost_bps
            ));
        }
        if self.max_positions == Some(0) {
            return invalid("max_positions=0 allows no position; use at least 1".to_owned());
        }
        Ok(())
    }
}

/// A single trade in a `simulate_rebalance` result.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(deny_unknown_fields)]
pub struct Trade {
    /// Ticker traded.
    pub ticker: String,
    /// Buy or sell.
    pub direction: TradeDirection,
    /// Absolute change in weight this trade represents, in `[0, 1]`.
    pub delta_weight: f64,
}

/// Direction of a [`Trade`]. Serialized as `"buy"` / `"sell"`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum TradeDirection {
    /// Increase the position.
    Buy,
    /// Decrease the position.
    Sell,
}

/// The one error shape shared by all three tools (AGENTS.md principle #3: fail loudly and
/// specifically).
///
/// Serialized with a `kind` tag, e.g. `{"kind": "infeasible", "reason": "..."}`.
#[derive(Debug, Clone, PartialEq, Eq, Error, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ToolError {
    /// The constraint set has no feasible solution; `reason` names the binding constraint(s).
    #[error("infeasible: {reason}")]
    Infeasible {
        /// Which constraint(s) make the problem infeasible.
        reason: String,
    },
    /// A ticker is not in the v0 universe.
    #[error("unknown ticker: {ticker}")]
    UnknownTicker {
        /// The ticker that was not found.
        ticker: String,
    },
    /// An index id is not known.
    #[error("unknown index: {index_id}")]
    UnknownIndex {
        /// The index id that was not found.
        index_id: String,
    },
    /// The constraint values are incoherent on their own.
    #[error("invalid constraints: {reason}")]
    InvalidConstraints {
        /// Which rule the constraints break.
        reason: String,
    },
    /// A basket is malformed (bad weight, duplicate ticker, not fully invested).
    #[error("invalid basket: {reason}")]
    InvalidBasket {
        /// Which rule the basket breaks.
        reason: String,
    },
    /// The solver failed for a reason other than infeasibility (numerical trouble, internal
    /// error). Never used for an infeasible problem, which is reported as such.
    #[error("solver error: {reason}")]
    SolverError {
        /// The solver's own message.
        reason: String,
    },
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::de::DeserializeOwned;

    fn round_trip<T>(value: &T) -> T
    where
        T: Serialize + DeserializeOwned,
    {
        let json = serde_json::to_string(value).expect("serialize");
        serde_json::from_str(&json).expect("deserialize")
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

    #[test]
    fn every_type_round_trips_through_json() {
        let security = Security {
            ticker: "AAPL".into(),
            name: "Apple Inc.".into(),
            sector: "Information Technology".into(),
        };
        assert_eq!(round_trip(&security), security);

        let index = Index {
            id: "us_large_cap_30".into(),
            name: "US Large Cap 30".into(),
            constituents: vec![IndexConstituent {
                ticker: "AAPL".into(),
                weight: 1.0,
            }],
        };
        assert_eq!(round_trip(&index), index);

        let b = basket(&[("AAPL", 0.6), ("MSFT", 0.4)]);
        assert_eq!(round_trip(&b), b);

        let constraints = Constraints {
            min_weight: 0.01,
            max_weight: 0.1,
            max_positions: Some(20),
            transaction_cost_bps: 5.0,
        };
        assert_eq!(round_trip(&constraints), constraints);

        let trade = Trade {
            ticker: "AAPL".into(),
            direction: TradeDirection::Sell,
            delta_weight: 0.02,
        };
        assert_eq!(round_trip(&trade), trade);

        let error = ToolError::Infeasible {
            reason: "max_weight=0.01 × 30 securities < 1".into(),
        };
        assert_eq!(round_trip(&error), error);
    }

    #[test]
    fn wire_names_are_snake_case() {
        let trade = Trade {
            ticker: "XOM".into(),
            direction: TradeDirection::Buy,
            delta_weight: 0.5,
        };
        assert_eq!(
            serde_json::to_value(&trade).expect("serialize"),
            serde_json::json!({"ticker": "XOM", "direction": "buy", "delta_weight": 0.5})
        );

        let error = ToolError::UnknownIndex {
            index_id: "sp500".into(),
        };
        assert_eq!(
            serde_json::to_value(&error).expect("serialize"),
            serde_json::json!({"kind": "unknown_index", "index_id": "sp500"})
        );

        let value = serde_json::to_value(Constraints::default()).expect("serialize");
        assert_eq!(
            value,
            serde_json::json!({
                "min_weight": 0.0,
                "max_weight": 1.0,
                "max_positions": null,
                "transaction_cost_bps": 0.0
            })
        );
    }

    #[test]
    fn missing_constraint_fields_take_the_spec_defaults() {
        let parsed: Constraints = serde_json::from_str("{}").expect("deserialize");
        assert_eq!(parsed, Constraints::default());

        let parsed: Constraints =
            serde_json::from_str(r#"{"max_weight": 0.1}"#).expect("deserialize");
        assert_eq!(
            parsed,
            Constraints {
                max_weight: 0.1,
                ..Constraints::default()
            }
        );
    }

    #[test]
    fn unknown_fields_are_rejected() {
        let result = serde_json::from_str::<Constraints>(r#"{"max_wieght": 0.1}"#);
        assert!(result.is_err());
    }

    #[test]
    fn default_constraints_are_valid() {
        assert_eq!(Constraints::default().validate(), Ok(()));
    }

    #[test]
    fn invalid_constraints_are_rejected_with_a_reason() {
        let cases = [
            (
                Constraints {
                    min_weight: -0.1,
                    ..Constraints::default()
                },
                "min_weight=-0.1 must be in [0, 1]",
            ),
            (
                Constraints {
                    max_weight: 1.5,
                    ..Constraints::default()
                },
                "max_weight=1.5 must be in [0, 1]",
            ),
            (
                Constraints {
                    min_weight: 0.2,
                    max_weight: 0.1,
                    ..Constraints::default()
                },
                "min_weight=0.2 is greater than max_weight=0.1",
            ),
            (
                Constraints {
                    transaction_cost_bps: -1.0,
                    ..Constraints::default()
                },
                "transaction_cost_bps=-1 must be a non-negative number",
            ),
            (
                Constraints {
                    max_weight: f64::NAN,
                    ..Constraints::default()
                },
                "max_weight=NaN must be in [0, 1]",
            ),
            (
                Constraints {
                    max_positions: Some(0),
                    ..Constraints::default()
                },
                "max_positions=0 allows no position; use at least 1",
            ),
        ];
        for (constraints, reason) in cases {
            assert_eq!(
                constraints.validate(),
                Err(ToolError::InvalidConstraints {
                    reason: reason.to_owned()
                })
            );
        }
    }

    #[test]
    fn equal_bounds_are_valid() {
        let constraints = Constraints {
            min_weight: 0.05,
            max_weight: 0.05,
            ..Constraints::default()
        };
        assert_eq!(constraints.validate(), Ok(()));
    }

    #[test]
    fn fully_invested_basket_is_valid() {
        assert_eq!(basket(&[("AAPL", 0.7), ("MSFT", 0.3)]).validate(), Ok(()));
        assert_eq!(
            basket(&[("AAPL", 0.5), ("MSFT", 0.5 + 1e-9)]).validate(),
            Ok(())
        );
    }

    #[test]
    fn invalid_baskets_are_rejected_with_a_reason() {
        let cases = [
            (
                basket(&[("AAPL", 1.2), ("MSFT", -0.2)]),
                "weight of AAPL is 1.2, expected a fraction in [0, 1]",
            ),
            (
                basket(&[("AAPL", 0.5), ("AAPL", 0.5)]),
                "ticker AAPL appears more than once",
            ),
            (
                basket(&[("AAPL", 0.5), ("MSFT", 0.25)]),
                "weights sum to 0.75, expected 1.0 (fully invested)",
            ),
            (
                Basket::default(),
                "weights sum to 0, expected 1.0 (fully invested)",
            ),
        ];
        for (b, reason) in cases {
            assert_eq!(
                b.validate(),
                Err(ToolError::InvalidBasket {
                    reason: reason.to_owned()
                })
            );
        }
    }

    #[test]
    fn tool_errors_display_a_readable_message() {
        let error = ToolError::Infeasible {
            reason: "max_positions=5 cannot satisfy max_weight=0.10".into(),
        };
        assert_eq!(
            error.to_string(),
            "infeasible: max_positions=5 cannot satisfy max_weight=0.10"
        );
        assert_eq!(
            ToolError::UnknownTicker {
                ticker: "ZZZZ".into()
            }
            .to_string(),
            "unknown ticker: ZZZZ"
        );
    }
}
