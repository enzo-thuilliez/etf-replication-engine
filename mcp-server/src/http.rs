//! Minimal HTTP API over the same engine functions as the MCP tools, for the dashboard.
//!
//! `POST /optimize_basket`, `POST /compute_tracking_error` and `POST /simulate_rebalance` take
//! and return the same JSON as the MCP tools (docs/SPECS.md §2). Two read-only routes expose the
//! static dataset, which the dashboard needs to draw a basket against its index:
//! - `GET /indices/{id}`: an [`IndexResponse`], the [`engine::Index`] (id, name, weighted
//!   constituents) plus `history_days`, the trading days of return history behind it;
//! - `GET /securities`: the universe, as a list of [`engine::Security`] (ticker, name, sector).
//!
//! Status codes:
//! - `200` with the result (an infeasible `optimize_basket` included, with `feasible: false`);
//! - `422` with the `ToolError` JSON (`{"kind": ..., ...}`) for an input the engine rejects,
//!   e.g. an unknown index id;
//! - `500` with the `ToolError` JSON for a solver failure;
//! - axum's own `400` / `415` / `422` for a body that is not JSON of the request type, with a
//!   [`RequestError`] body (`{"kind": "invalid_request", "reason": ...}`), so every error the
//!   dashboard sees is JSON with a `kind`.
//!
//! No auth and no CORS: the server binds to `127.0.0.1` by default (see `main.rs`) and the
//! dashboard reaches it through a proxy (Vite in dev). A container binds `0.0.0.0` inside its
//! own network namespace; publishing that port beyond the local machine is not supported.

use std::sync::Arc;

use axum::extract::rejection::JsonRejection;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use engine::{
    compute_tracking_error, optimize_basket, simulate_rebalance, Dataset, Index, OptimizeRequest,
    RebalanceRequest, ToolError, TrackingErrorRequest,
};
use serde::{Deserialize, Serialize};

/// Body of a request the HTTP layer rejects before it reaches the engine (malformed JSON, a
/// missing or unknown field, a wrong content type). Engine rejections are [`ToolError`]s.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum RequestError {
    /// The body is not valid JSON of the route's request type.
    InvalidRequest {
        /// What is wrong with the body, as axum reports it.
        reason: String,
    },
}

/// Body of `GET /indices/{id}`: the index, flattened, plus the length of its return history.
///
/// `history_days` is the largest `lookback_days` that `compute_tracking_error` accepts, so the
/// dashboard can bound its input instead of learning the limit from an error.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct IndexResponse {
    /// The index: id, name and weighted constituents.
    #[serde(flatten)]
    #[cfg_attr(feature = "ts", ts(flatten))]
    pub index: Index,
    /// Trading days of return history in the dataset (v0: 252).
    #[cfg_attr(feature = "ts", ts(as = "u32"))]
    pub history_days: usize,
}

/// The router for the three operations and the read-only dataset routes, sharing one loaded
/// dataset.
pub fn router(data: Arc<Dataset>) -> Router {
    Router::new()
        .route("/optimize_basket", post(optimize))
        .route("/compute_tracking_error", post(tracking_error))
        .route("/simulate_rebalance", post(rebalance))
        .route("/indices/{id}", get(index))
        .route("/securities", get(securities))
        .with_state(data)
}

type Body<T> = Result<Json<T>, JsonRejection>;

async fn optimize(State(data): State<Arc<Dataset>>, body: Body<OptimizeRequest>) -> Response {
    match body {
        Ok(Json(request)) => respond(optimize_basket(&data, &request)),
        Err(rejection) => reject(&rejection),
    }
}

async fn tracking_error(
    State(data): State<Arc<Dataset>>,
    body: Body<TrackingErrorRequest>,
) -> Response {
    match body {
        Ok(Json(request)) => respond(compute_tracking_error(&data, &request)),
        Err(rejection) => reject(&rejection),
    }
}

async fn rebalance(State(data): State<Arc<Dataset>>, body: Body<RebalanceRequest>) -> Response {
    match body {
        Ok(Json(request)) => respond(simulate_rebalance(&data, &request)),
        Err(rejection) => reject(&rejection),
    }
}

async fn index(State(data): State<Arc<Dataset>>, Path(id): Path<String>) -> Response {
    respond(data.index(&id).map(|index| IndexResponse {
        index: index.clone(),
        history_days: data.trading_days(),
    }))
}

async fn securities(State(data): State<Arc<Dataset>>) -> Response {
    (StatusCode::OK, Json(data.securities())).into_response()
}

/// An axum body rejection as a JSON [`RequestError`], keeping axum's status code.
fn reject(rejection: &JsonRejection) -> Response {
    let error = RequestError::InvalidRequest {
        reason: rejection.body_text(),
    };
    (rejection.status(), Json(error)).into_response()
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
