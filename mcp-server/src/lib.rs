//! The engine's three operations as MCP tools (and, in [`http`], as an HTTP API) (contract: `AGENTS.md`, schemas: docs/SPECS.md §2).
//!
//! Every tool is a thin wrapper: it deserializes the request into the engine's own type, calls
//! the engine function, and serializes the engine's result. No optimization logic lives here.
//!
//! Results are returned as structured content (`structuredContent`, plus the same JSON as
//! text). A [`ToolError`] becomes a tool-level error result (`isError: true`) whose structured
//! content is the error itself, e.g. `{"kind": "unknown_ticker", "ticker": "ZZZZ"}`, so the
//! agent sees the specific reason (AGENTS.md principle #3). An infeasible `optimize_basket` is a
//! normal result with `feasible: false`, not an error.

use std::sync::Arc;

pub mod http;

use engine::{
    compute_tracking_error, optimize_basket, simulate_rebalance, Dataset, OptimizeRequest,
    RebalanceRequest, ToolError, TrackingErrorRequest,
};
use rmcp::handler::server::router::tool::ToolRouter;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::CallToolResult;
use rmcp::{tool, tool_handler, tool_router, ErrorData, ServerHandler};
use serde_json::Value;

/// The MCP server: the dataset, loaded once, and the tool router.
#[derive(Clone)]
pub struct ReplicationServer {
    data: Arc<Dataset>,
    tool_router: ToolRouter<Self>,
}

#[tool_router]
impl ReplicationServer {
    /// A server over `data`.
    #[must_use]
    pub fn new(data: Dataset) -> Self {
        Self::shared(Arc::new(data))
    }

    /// A server over an already shared dataset (e.g. the one the HTTP API also uses).
    #[must_use]
    pub fn shared(data: Arc<Dataset>) -> Self {
        Self {
            data,
            tool_router: Self::tool_router(),
        }
    }

    /// `optimize_basket`.
    #[tool(
        name = "optimize_basket",
        description = "Propose basket weights that track an index as closely as possible under \
            constraints: position bounds (min_weight, max_weight), an optional cap on the number \
            of positions (max_positions) and a flat transaction cost (transaction_cost_bps) \
            charged on the distance from current_basket if given. The universe defaults to the \
            index constituents. Returns the basket, its expected tracking error in bps and \
            feasible=true, or feasible=false with infeasible_reason naming the binding \
            constraint. Read-only: nothing is traded or stored."
    )]
    fn optimize_basket(
        &self,
        Parameters(request): Parameters<OptimizeRequest>,
    ) -> Result<CallToolResult, ErrorData> {
        respond(optimize_basket(&self.data, &request))
    }

    /// `compute_tracking_error`.
    #[tool(
        name = "compute_tracking_error",
        description = "Measure how far a fully invested basket drifts from an index: annualized \
            tracking error, basket volatility and index volatility in bps over the last \
            lookback_days trading days (default: the full 252-day history), plus the active \
            weight per sector (basket sector weight minus index sector weight) to explain the \
            figure. Read-only."
    )]
    fn compute_tracking_error(
        &self,
        Parameters(request): Parameters<TrackingErrorRequest>,
    ) -> Result<CallToolResult, ErrorData> {
        respond(compute_tracking_error(&self.data, &request))
    }

    /// `simulate_rebalance`.
    #[tool(
        name = "simulate_rebalance",
        description = "Compute the trades needed to move from current_basket to target_basket \
            (one buy or sell per ticker whose weight changes), the turnover (sum of absolute \
            weight changes / 2) and the total cost in bps (transaction_cost_bps x turnover; \
            only that field of constraints is used). Nothing is re-optimized or executed."
    )]
    fn simulate_rebalance(
        &self,
        Parameters(request): Parameters<RebalanceRequest>,
    ) -> Result<CallToolResult, ErrorData> {
        respond(simulate_rebalance(&self.data, &request))
    }
}

/// Instructions sent to MCP clients at initialization.
#[tool_handler(
    router = self.tool_router,
    name = "etf-replication-engine",
    instructions = "Index replication tools over a static v0 dataset: 30 US large caps, the \
        us_large_cap_30 index (illustrative weights) and 252 days of synthetic returns. Weights \
        are fractions in [0, 1]; tracking error, volatility and costs are in basis points. \
        Every number you report must come from a tool result. Typical chain: optimize_basket, \
        then simulate_rebalance from the current holdings to the proposed basket."
)]
// The methods #[tool_handler] generates are async without .await.
#[allow(clippy::unused_async_trait_impl)]
impl ServerHandler for ReplicationServer {}

/// Engine result → MCP result: structured success, or a structured tool error carrying the
/// [`ToolError`]. Only a failure to serialize (a bug) is a protocol error.
fn respond<T: serde::Serialize>(result: Result<T, ToolError>) -> Result<CallToolResult, ErrorData> {
    match result {
        Ok(value) => Ok(CallToolResult::structured(to_json(&value)?)),
        Err(error) => Ok(CallToolResult::structured_error(to_json(&error)?)),
    }
}

fn to_json<T: serde::Serialize>(value: &T) -> Result<Value, ErrorData> {
    serde_json::to_value(value)
        .map_err(|e| ErrorData::internal_error(format!("cannot serialize the result: {e}"), None))
}
