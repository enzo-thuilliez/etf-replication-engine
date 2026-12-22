//! `optimize_basket` (docs/SPECS.md §2 and §4, AGENTS.md contract).
//!
//! A linear program solved with `good_lp` + `HiGHS`, over one weight `w_i` per security of the
//! candidate universe:
//!
//! ```text
//! minimise   Σ |w_i − index_i|  +  (transaction_cost_bps / 10 000) · Σ |w_i − current_i|
//! subject to Σ w_i = 1,   min_weight ≤ w_i ≤ max_weight
//! ```
//!
//! The absolute values are linearized with one auxiliary variable each (`d_i ≥ ±(w_i − x_i)`).
//! The cost term exists only when a current basket is given. The cost rate is converted from
//! bps to a fraction so both terms are in the same unit (a weight distance): at 10 bps, moving
//! 1% of the basket costs 0.001% of tracking proxy, not 10 times the tracking term.
//!
//! The objective is an L1 proxy of tracking error; the reported `expected_tracking_error_bps`
//! is the real, return-based figure from [`compute_tracking_error`].
//!
//! In this LP `min_weight` applies to every security of the universe (none can be left at 0).
//! "Either 0 or at least `min_weight`" needs a binary per security and arrives with the MIP
//! of `max_positions` (#6).

use std::collections::{BTreeMap, HashSet};

use good_lp::solvers::highs::highs;
use good_lp::{
    constraint, variable, Expression, ProblemVariables, ResolutionError, Solution, SolverModel,
    Variable,
};
use serde::{Deserialize, Serialize};

use crate::dataset::Dataset;
use crate::model::{Basket, BasketPosition, Constraints, ToolError};
use crate::tracking_error::{compute_tracking_error, TrackingErrorRequest, BPS_PER_UNIT};

/// Solver weights below this are reported as 0 and dropped from the basket.
pub const ZERO_WEIGHT_TOLERANCE: f64 = 1e-9;
/// Slack on the bound checks, so `max_weight × n` landing a rounding error below 1 still counts
/// as feasible.
const FEASIBILITY_TOLERANCE: f64 = 1e-9;

/// Input of `optimize_basket`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OptimizeRequest {
    /// Target index id (v0: `us_large_cap_30`).
    pub index_id: String,
    /// Candidate tickers the basket may hold. Defaults to the index constituents.
    #[serde(default)]
    pub universe: Option<Vec<String>>,
    /// Weight bounds, cardinality and cost rate. Missing fields take their defaults.
    #[serde(default)]
    pub constraints: Constraints,
    /// The basket held today. When given, the cost of trading away from it is in the objective.
    #[serde(default)]
    pub current_basket: Option<Basket>,
}

/// Output of `optimize_basket`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OptimizeResult {
    /// Whether a basket satisfies every constraint. If `false`, `basket` and
    /// `expected_tracking_error_bps` are `null` and `infeasible_reason` says why.
    pub feasible: bool,
    /// The proposed basket, positions sorted by ticker, zero weights left out.
    pub basket: Option<Basket>,
    /// Tracking error of `basket` against the index, from `compute_tracking_error` over the full
    /// history (not the solver's L1 objective).
    pub expected_tracking_error_bps: Option<f64>,
    /// Which constraint(s) make the problem infeasible. Set iff `feasible` is `false`.
    pub infeasible_reason: Option<String>,
}

impl OptimizeResult {
    fn infeasible(reason: String) -> Self {
        Self {
            feasible: false,
            basket: None,
            expected_tracking_error_bps: None,
            infeasible_reason: Some(reason),
        }
    }
}

/// Proposes basket weights that track the index as closely as possible (L1 proxy) under the
/// constraints, net of the cost of trading from `current_basket` if given.
///
/// An infeasible constraint set is a normal answer (`feasible = false` with a reason), not an
/// error. Deterministic: `HiGHS` runs single-threaded with fixed options on a model built in a
/// fixed order, so identical inputs give identical weights.
///
/// # Errors
///
/// - [`ToolError::UnknownIndex`] / [`ToolError::UnknownTicker`] for ids outside the dataset;
/// - [`ToolError::InvalidConstraints`] for incoherent constraints, a duplicate universe ticker,
///   or `max_positions` (not supported by the LP yet);
/// - [`ToolError::InvalidBasket`] for a malformed `current_basket`;
/// - [`ToolError::SolverError`] if `HiGHS` fails for a reason other than infeasibility.
pub fn optimize_basket(
    data: &Dataset,
    request: &OptimizeRequest,
) -> Result<OptimizeResult, ToolError> {
    let index = data.index(&request.index_id)?;
    let constraints = &request.constraints;
    constraints.validate()?;
    if let Some(k) = constraints.max_positions {
        return Err(ToolError::InvalidConstraints {
            reason: format!(
                "max_positions={k} is not supported yet: the cardinality constraint (MIP) is \
                 not implemented; omit it or set it to null"
            ),
        });
    }
    let universe = resolve_universe(data, request)?;
    let current = current_weights(data, request.current_basket.as_ref())?;

    if let Some(reason) = bound_infeasibility(constraints, universe.len()) {
        return Ok(OptimizeResult::infeasible(reason));
    }

    let index_weights: BTreeMap<&str, f64> = index
        .constituents
        .iter()
        .map(|c| (c.ticker.as_str(), c.weight))
        .collect();
    let solved = match solve_lp(&universe, &index_weights, current.as_ref(), constraints)? {
        Ok(solved) => solved,
        Err(reason) => return Ok(OptimizeResult::infeasible(reason)),
    };

    let mut positions: Vec<BasketPosition> = universe
        .iter()
        .zip(solved)
        .filter(|(_, weight)| weight.abs() > ZERO_WEIGHT_TOLERANCE)
        .map(|(&ticker, weight)| BasketPosition {
            ticker: ticker.to_owned(),
            weight,
        })
        .collect();
    positions.sort_by(|a, b| a.ticker.cmp(&b.ticker));
    let basket = Basket { positions };

    let report = compute_tracking_error(
        data,
        &TrackingErrorRequest {
            index_id: request.index_id.clone(),
            basket: basket.clone(),
            lookback_days: None,
        },
    )?;

    Ok(OptimizeResult {
        feasible: true,
        basket: Some(basket),
        expected_tracking_error_bps: Some(report.tracking_error_bps),
        infeasible_reason: None,
    })
}

/// The candidate tickers: the request's universe, or the index constituents by default.
/// Every ticker must be known and listed once.
fn resolve_universe<'a>(
    data: &'a Dataset,
    request: &'a OptimizeRequest,
) -> Result<Vec<&'a str>, ToolError> {
    let universe: Vec<&str> = match &request.universe {
        Some(tickers) => tickers.iter().map(String::as_str).collect(),
        None => data
            .index(&request.index_id)?
            .constituents
            .iter()
            .map(|c| c.ticker.as_str())
            .collect(),
    };
    data.check_tickers(universe.iter().copied())?;
    let mut seen = HashSet::with_capacity(universe.len());
    if let Some(duplicate) = universe.iter().find(|t| !seen.insert(**t)) {
        return Err(ToolError::InvalidConstraints {
            reason: format!("universe lists {duplicate} more than once"),
        });
    }
    Ok(universe)
}

/// The current basket's weights by ticker, after validating it.
fn current_weights<'a>(
    data: &Dataset,
    basket: Option<&'a Basket>,
) -> Result<Option<BTreeMap<&'a str, f64>>, ToolError> {
    let Some(basket) = basket else {
        return Ok(None);
    };
    basket.validate()?;
    data.check_tickers(basket.positions.iter().map(|p| p.ticker.as_str()))?;
    Ok(Some(
        basket
            .positions
            .iter()
            .map(|p| (p.ticker.as_str(), p.weight))
            .collect(),
    ))
}

/// Builds and solves the LP. Returns one weight per universe ticker (same order), or
/// `Err(reason)` inside the `Ok` when `HiGHS` proves the problem infeasible.
fn solve_lp(
    universe: &[&str],
    index_weights: &BTreeMap<&str, f64>,
    current: Option<&BTreeMap<&str, f64>>,
    constraints: &Constraints,
) -> Result<Result<Vec<f64>, String>, ToolError> {
    let cost_rate = constraints.transaction_cost_bps / BPS_PER_UNIT;
    let mut vars = ProblemVariables::new();
    let weights: Vec<Variable> = universe
        .iter()
        .map(|_| {
            vars.add(
                variable()
                    .min(constraints.min_weight)
                    .max(constraints.max_weight),
            )
        })
        .collect();
    let mut objective = Expression::from(0.0);
    let mut model_constraints = Vec::new();
    for (&ticker, &w) in universe.iter().zip(&weights) {
        let target = index_weights.get(ticker).copied().unwrap_or(0.0);
        let deviation = vars.add(variable().min(0.0));
        model_constraints.push(constraint!(deviation >= w - target));
        model_constraints.push(constraint!(deviation >= target - w));
        objective += deviation;

        if let Some(current) = current {
            let held = current.get(ticker).copied().unwrap_or(0.0);
            let traded = vars.add(variable().min(0.0));
            model_constraints.push(constraint!(traded >= w - held));
            model_constraints.push(constraint!(traded >= held - w));
            objective += cost_rate * traded;
        }
    }
    let total: Expression = weights.iter().sum();
    model_constraints.push(constraint!(total == 1.0));

    let mut problem = vars
        .minimise(objective)
        .using(highs)
        .set_threads(1)
        .with_all(model_constraints);
    problem.set_verbose(false);

    match problem.solve() {
        Ok(solution) => Ok(Ok(weights.iter().map(|&w| solution.value(w)).collect())),
        Err(ResolutionError::Infeasible) => Ok(Err(format!(
            "no basket satisfies min_weight={}, max_weight={} and full investment over the \
             {}-security universe",
            constraints.min_weight,
            constraints.max_weight,
            universe.len()
        ))),
        Err(error) => Err(ToolError::SolverError {
            reason: error.to_string(),
        }),
    }
}

/// Bound-only infeasibility, detected before solving so the reason names the constraint.
#[allow(clippy::cast_precision_loss)] // a universe size is far below 2^52
fn bound_infeasibility(constraints: &Constraints, universe_size: usize) -> Option<String> {
    if universe_size == 0 {
        return Some("the universe is empty: there is nothing to hold".to_owned());
    }
    let n = universe_size as f64;
    let max_total = constraints.max_weight * n;
    if max_total < 1.0 - FEASIBILITY_TOLERANCE {
        return Some(format!(
            "max_weight={} × {universe_size} securities in the universe = {max_total} < 1: the \
             basket cannot be fully invested; raise max_weight or widen the universe",
            constraints.max_weight
        ));
    }
    let min_total = constraints.min_weight * n;
    if min_total > 1.0 + FEASIBILITY_TOLERANCE {
        return Some(format!(
            "min_weight={} × {universe_size} securities in the universe = {min_total} > 1: \
             every security must hold at least min_weight, which over-invests the basket; \
             lower min_weight or narrow the universe",
            constraints.min_weight
        ));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dataset::INDEX_ID;

    /// Index A 50%, B 30%, C 20%, in three sectors.
    fn toy() -> Dataset {
        Dataset::from_csv(
            "ticker,name,sector\nAAA,Alpha,Tech\nBBB,Beta,Energy\nCCC,Gamma,Utilities\n",
            "ticker,weight\nAAA,0.5\nBBB,0.3\nCCC,0.2\n",
            "day,AAA,BBB,CCC\n1,0.01,-0.01,0.002\n2,-0.02,0.01,0.0\n3,0.015,0.005,-0.004\n",
        )
        .expect("toy dataset")
    }

    fn request() -> OptimizeRequest {
        OptimizeRequest {
            index_id: INDEX_ID.to_owned(),
            universe: None,
            constraints: Constraints::default(),
            current_basket: None,
        }
    }

    fn weights(result: &OptimizeResult) -> BTreeMap<String, f64> {
        result
            .basket
            .as_ref()
            .expect("feasible basket")
            .positions
            .iter()
            .map(|p| (p.ticker.clone(), p.weight))
            .collect()
    }

    fn assert_weights(result: &OptimizeResult, expected: &[(&str, f64)]) {
        let actual = weights(result);
        assert_eq!(actual.len(), expected.len(), "positions: {actual:?}");
        for (ticker, weight) in expected {
            let got = actual[*ticker];
            assert!(
                (got - weight).abs() < 1e-7,
                "{ticker}: expected {weight}, got {got}"
            );
        }
    }

    #[test]
    fn unconstrained_full_universe_replicates_the_index() {
        let result = optimize_basket(&toy(), &request()).expect("result");
        assert!(result.feasible);
        assert_eq!(result.infeasible_reason, None);
        assert_weights(&result, &[("AAA", 0.5), ("BBB", 0.3), ("CCC", 0.2)]);
        assert!(result.expected_tracking_error_bps.expect("te") < 1e-3);
    }

    #[test]
    fn hand_checked_universe_subset_with_a_weight_cap() {
        // Universe {A, B}, max 0.5: w_A ≤ 0.5 and w_B = 1 − w_A, so w_B ≥ 0.5. L1 =
        // |w_A − 0.5| + |w_B − 0.3| + 0.2 is minimal at w_A = 0.5, w_B = 0.5 (L1 = 0.4).
        let result = optimize_basket(
            &toy(),
            &OptimizeRequest {
                universe: Some(vec!["AAA".into(), "BBB".into()]),
                constraints: Constraints {
                    max_weight: 0.5,
                    ..Constraints::default()
                },
                ..request()
            },
        )
        .expect("result");
        assert_weights(&result, &[("AAA", 0.5), ("BBB", 0.5)]);
        assert!(result.expected_tracking_error_bps.expect("te") > 0.0);
    }

    #[test]
    fn min_weight_applies_to_every_universe_security() {
        let result = optimize_basket(
            &toy(),
            &OptimizeRequest {
                constraints: Constraints {
                    min_weight: 0.25,
                    ..Constraints::default()
                },
                ..request()
            },
        )
        .expect("result");
        let w = weights(&result);
        assert!(w.values().all(|weight| *weight >= 0.25 - 1e-9));
        assert!((w["CCC"] - 0.25).abs() < 1e-7);
    }

    #[test]
    fn high_cost_keeps_the_current_basket() {
        // Holding 100% A. Moving a unit of weight from A to B saves 2 units of L1 and costs
        // 2 × rate. At 30 000 bps (rate 3) staying put is optimal; at 0 bps the index is.
        let current = Basket {
            positions: vec![BasketPosition {
                ticker: "AAA".into(),
                weight: 1.0,
            }],
        };
        let expensive = optimize_basket(
            &toy(),
            &OptimizeRequest {
                constraints: Constraints {
                    transaction_cost_bps: 30_000.0,
                    ..Constraints::default()
                },
                current_basket: Some(current.clone()),
                ..request()
            },
        )
        .expect("result");
        assert_weights(&expensive, &[("AAA", 1.0)]);

        let free = optimize_basket(
            &toy(),
            &OptimizeRequest {
                current_basket: Some(current),
                ..request()
            },
        )
        .expect("result");
        assert_weights(&free, &[("AAA", 0.5), ("BBB", 0.3), ("CCC", 0.2)]);
    }

    #[test]
    fn infeasible_bounds_name_the_binding_constraint() {
        let data = Dataset::builtin().expect("builtin dataset");
        let too_low_cap = optimize_basket(
            &data,
            &OptimizeRequest {
                constraints: Constraints {
                    max_weight: 0.03,
                    ..Constraints::default()
                },
                ..request()
            },
        )
        .expect("result");
        assert!(!too_low_cap.feasible);
        assert_eq!(too_low_cap.basket, None);
        assert_eq!(too_low_cap.expected_tracking_error_bps, None);
        let reason = too_low_cap.infeasible_reason.expect("reason");
        assert!(
            reason.starts_with("max_weight=0.03 × 30 securities"),
            "{reason}"
        );

        let too_high_floor = optimize_basket(
            &data,
            &OptimizeRequest {
                constraints: Constraints {
                    min_weight: 0.04,
                    ..Constraints::default()
                },
                ..request()
            },
        )
        .expect("result");
        let reason = too_high_floor.infeasible_reason.expect("reason");
        assert!(
            reason.starts_with("min_weight=0.04 × 30 securities"),
            "{reason}"
        );

        let empty = optimize_basket(
            &data,
            &OptimizeRequest {
                universe: Some(Vec::new()),
                ..request()
            },
        )
        .expect("result");
        assert_eq!(
            empty.infeasible_reason.as_deref(),
            Some("the universe is empty: there is nothing to hold")
        );
    }

    #[test]
    fn exact_bound_is_feasible() {
        // 10 securities × max 0.1 = 1: only the equal-weight basket fits.
        let data = Dataset::builtin().expect("builtin dataset");
        let universe: Vec<String> = data.securities()[..10]
            .iter()
            .map(|s| s.ticker.clone())
            .collect();
        let result = optimize_basket(
            &data,
            &OptimizeRequest {
                universe: Some(universe),
                constraints: Constraints {
                    max_weight: 0.1,
                    ..Constraints::default()
                },
                ..request()
            },
        )
        .expect("result");
        assert!(result.feasible);
        assert!(weights(&result).values().all(|w| (w - 0.1).abs() < 1e-7));
    }

    #[test]
    fn builtin_capped_basket_respects_bounds_and_is_deterministic() {
        let data = Dataset::builtin().expect("builtin dataset");
        let req = OptimizeRequest {
            constraints: Constraints {
                max_weight: 0.08,
                transaction_cost_bps: 10.0,
                ..Constraints::default()
            },
            current_basket: Some(Basket {
                positions: vec![
                    BasketPosition {
                        ticker: "AAPL".into(),
                        weight: 0.5,
                    },
                    BasketPosition {
                        ticker: "XOM".into(),
                        weight: 0.5,
                    },
                ],
            }),
            ..request()
        };
        let first = optimize_basket(&data, &req).expect("result");
        let second = optimize_basket(&data, &req).expect("result");
        assert_eq!(
            serde_json::to_string(&first).expect("json"),
            serde_json::to_string(&second).expect("json")
        );

        let basket = first.basket.expect("basket");
        assert_eq!(basket.validate(), Ok(()));
        assert!(basket.positions.iter().all(|p| p.weight <= 0.08 + 1e-9));
        assert!(basket
            .positions
            .windows(2)
            .all(|w| w[0].ticker < w[1].ticker));
        assert!(first.expected_tracking_error_bps.expect("te") > 0.0);
    }

    #[test]
    fn bad_inputs_return_specific_errors() {
        let data = toy();
        assert_eq!(
            optimize_basket(
                &data,
                &OptimizeRequest {
                    index_id: "sp500".into(),
                    ..request()
                }
            ),
            Err(ToolError::UnknownIndex {
                index_id: "sp500".into()
            })
        );
        assert_eq!(
            optimize_basket(
                &data,
                &OptimizeRequest {
                    universe: Some(vec!["AAA".into(), "ZZZ".into()]),
                    ..request()
                }
            ),
            Err(ToolError::UnknownTicker {
                ticker: "ZZZ".into()
            })
        );
        assert_eq!(
            optimize_basket(
                &data,
                &OptimizeRequest {
                    universe: Some(vec!["AAA".into(), "AAA".into()]),
                    ..request()
                }
            ),
            Err(ToolError::InvalidConstraints {
                reason: "universe lists AAA more than once".into()
            })
        );
        assert!(matches!(
            optimize_basket(
                &data,
                &OptimizeRequest {
                    constraints: Constraints {
                        min_weight: 0.6,
                        max_weight: 0.5,
                        ..Constraints::default()
                    },
                    ..request()
                }
            ),
            Err(ToolError::InvalidConstraints { .. })
        ));
        assert!(matches!(
            optimize_basket(
                &data,
                &OptimizeRequest {
                    constraints: Constraints {
                        max_positions: Some(2),
                        ..Constraints::default()
                    },
                    ..request()
                }
            ),
            Err(ToolError::InvalidConstraints { .. })
        ));
        assert!(matches!(
            optimize_basket(
                &data,
                &OptimizeRequest {
                    current_basket: Some(Basket::default()),
                    ..request()
                }
            ),
            Err(ToolError::InvalidBasket { .. })
        ));
    }

    #[test]
    fn request_wire_shape_takes_defaults() {
        let parsed: OptimizeRequest =
            serde_json::from_str(r#"{"index_id": "us_large_cap_30"}"#).expect("deserialize");
        assert_eq!(parsed, request());
        let parsed: OptimizeRequest = serde_json::from_str(
            r#"{"index_id": "us_large_cap_30", "constraints": {"max_weight": 0.05}}"#,
        )
        .expect("deserialize");
        assert_eq!(
            parsed.constraints,
            Constraints {
                max_weight: 0.05,
                ..Constraints::default()
            }
        );
    }
}
