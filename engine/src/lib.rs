//! Core optimization engine for index replication and ETF basket rebalancing.
//!
//! The tools (`optimize_basket`, `compute_tracking_error`, `simulate_rebalance`) follow the
//! contract in `AGENTS.md`; their shared types live in [`model`]. See `PROJECT.md` for the
//! domain problem this crate solves.

pub mod model;

pub use model::{
    Basket, BasketPosition, Constraints, Index, IndexConstituent, Security, ToolError, Trade,
    TradeDirection,
};
