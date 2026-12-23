//! Minimal HTTP API over the same engine functions as the MCP tools, for the dashboard
//! (Phase 2).
//!
//! `POST /optimize_basket`, `POST /compute_tracking_error` and `POST /simulate_rebalance` take
//! and return the same JSON as the MCP tools (docs/SPECS.md §2):
//! - `200` with the engine's result on success (an infeasible `optimize_basket` included, with
//!   `feasible: false`);
//! - `422` with the `ToolError` JSON (`{"kind": ..., ...}`) for an input the engine rejects;
//! - `500` with the `ToolError` JSON for a solver failure;
//! - axum's own `400` / `415` / `422` for a body that is not valid JSON of the request type.
//!
//! No auth and no CORS: the server binds to `127.0.0.1` only (see `main.rs`).

use std::sync::Arc;

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use axum::{Json, Router};
use engine::{
    compute_tracking_error, optimize_basket, simulate_rebalance, Dataset, OptimizeRequest,
    RebalanceRequest, ToolError, TrackingErrorRequest,
};
use serde::Serialize;

/// The router for the three operations, sharing one loaded dataset.
pub fn router(data: Arc<Dataset>) -> Router {
    Router::new()
        .route("/optimize_basket", post(optimize))
        .route("/compute_tracking_error", post(tracking_error))
        .route("/simulate_rebalance", post(rebalance))
        .with_state(data)
}

async fn optimize(
    State(data): State<Arc<Dataset>>,
    Json(request): Json<OptimizeRequest>,
) -> Response {
    respond(optimize_basket(&data, &request))
}

async fn tracking_error(
    State(data): State<Arc<Dataset>>,
    Json(request): Json<TrackingErrorRequest>,
) -> Response {
    respond(compute_tracking_error(&data, &request))
}

async fn rebalance(
    State(data): State<Arc<Dataset>>,
    Json(request): Json<RebalanceRequest>,
) -> Response {
    respond(simulate_rebalance(&data, &request))
}

fn respond<T: Serialize>(result: Result<T, ToolError>) -> Response {
    match result {
        Ok(value) => (StatusCode::OK, Json(value)).into_response(),
        Err(error) => {
            let status = match error {
                ToolError::SolverError { .. } => StatusCode::INTERNAL_SERVER_ERROR,
                ToolError::Infeasible { .. }
                | ToolError::UnknownTicker { .. }
                | ToolError::UnknownIndex { .. }
                | ToolError::InvalidConstraints { .. }
                | ToolError::InvalidBasket { .. } => StatusCode::UNPROCESSABLE_ENTITY,
            };
            (status, Json(error)).into_response()
        }
    }
}
