//! Core optimization engine for index replication and ETF basket rebalancing.
//!
//! The tools (`optimize_basket`, `compute_tracking_error`, `simulate_rebalance`) follow the
//! contract in `AGENTS.md`; their shared types live in [`model`] and the static v0 data in
//! [`dataset`]. See `PROJECT.md` for the domain problem this crate solves.

pub mod dataset;
pub mod model;
/// The LP/MIP optimizer (HiGHS through `good_lp`): only with the `solver` feature, on by
/// default. Without it the crate has no C++ dependency and builds for `wasm32`.
#[cfg(feature = "solver")]
pub mod optimize;
pub mod rebalance;
pub mod synthetic;
pub mod tracking_error;

pub use dataset::{DataError, Dataset};
pub use model::{
    Basket, BasketPosition, Constraints, Index, IndexConstituent, Security, ToolError, Trade,
    TradeDirection,
};
#[cfg(feature = "solver")]
pub use optimize::{optimize_basket, OptimizeRequest, OptimizeResult};
pub use rebalance::{simulate_rebalance, RebalanceRequest, RebalanceResult};
pub use tracking_error::{compute_tracking_error, TrackingErrorReport, TrackingErrorRequest};
