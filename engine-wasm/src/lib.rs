//! The engine's pure-Rust tools compiled to WebAssembly, so a browser can recompute a tracking
//! error or a rebalance cost as the user edits weights, with the same code and the same numbers
//! as the server (AGENTS.md principle 1).
//!
//! `optimize_basket` is not here: it needs `HiGHS`, a C++ solver, and stays behind the HTTP API.
//!
//! Each function takes the request JSON of the matching HTTP route (docs/SPECS.md §2) and
//! returns the result JSON. A failure is the same JSON error the API returns, with a `kind`:
//! a `ToolError` from the engine, or `invalid_request` for a body that is not the request type.
//! In JavaScript the error is thrown as a string holding that JSON.
//!
//! ```js
//! import init, { compute_tracking_error } from "./engine_wasm.js";
//! await init();
//! const report = JSON.parse(compute_tracking_error(JSON.stringify(request)));
//! ```

use std::sync::OnceLock;

use engine::{
    compute_tracking_error as engine_tracking_error, simulate_rebalance as engine_rebalance,
    Dataset, RebalanceRequest, ToolError, TrackingErrorRequest,
};
use serde::de::DeserializeOwned;
use serde::Serialize;
use wasm_bindgen::prelude::wasm_bindgen;
use wasm_bindgen::JsValue;

/// The builtin dataset, parsed once from the CSVs embedded in the engine.
fn dataset() -> Result<&'static Dataset, String> {
    static DATASET: OnceLock<Result<Dataset, String>> = OnceLock::new();
    DATASET
        .get_or_init(|| Dataset::builtin().map_err(|e| e.to_string()))
        .as_ref()
        .map_err(|reason| error_json("data_error", reason))
}

/// `{"kind": ..., "reason": ...}`, the shape of the HTTP API's `RequestError`.
fn error_json(kind: &str, reason: &str) -> String {
    serde_json::json!({ "kind": kind, "reason": reason }).to_string()
}

fn to_json<T: Serialize>(value: &T) -> String {
    serde_json::to_string(value).unwrap_or_else(|e| error_json("internal_error", &e.to_string()))
}

/// Parses the request, runs the tool on the builtin dataset and serializes the outcome.
fn run<Req, Res>(
    request_json: &str,
    tool: impl FnOnce(&Dataset, &Req) -> Result<Res, ToolError>,
) -> Result<String, String>
where
    Req: DeserializeOwned,
    Res: Serialize,
{
    let request: Req = serde_json::from_str(request_json)
        .map_err(|e| error_json("invalid_request", &e.to_string()))?;
    tool(dataset()?, &request)
        .map(|result| to_json(&result))
        .map_err(|error| to_json(&error))
}

/// `compute_tracking_error` on JSON: a `TrackingErrorRequest` in, a `TrackingErrorReport` out.
///
/// # Errors
///
/// The engine's `ToolError`, or `invalid_request`, as JSON.
pub fn tracking_error_json(request_json: &str) -> Result<String, String> {
    run::<TrackingErrorRequest, _>(request_json, engine_tracking_error)
}

/// `simulate_rebalance` on JSON: a `RebalanceRequest` in, a `RebalanceResult` out.
///
/// # Errors
///
/// The engine's `ToolError`, or `invalid_request`, as JSON.
pub fn rebalance_json(request_json: &str) -> Result<String, String> {
    run::<RebalanceRequest, _>(request_json, engine_rebalance)
}

/// JavaScript binding of [`tracking_error_json`]; throws the error JSON as a string.
///
/// # Errors
///
/// See [`tracking_error_json`].
#[wasm_bindgen]
pub fn compute_tracking_error(request_json: &str) -> Result<String, JsValue> {
    tracking_error_json(request_json).map_err(|e| JsValue::from_str(&e))
}

/// JavaScript binding of [`rebalance_json`]; throws the error JSON as a string.
///
/// # Errors
///
/// See [`rebalance_json`].
#[wasm_bindgen]
pub fn simulate_rebalance(request_json: &str) -> Result<String, JsValue> {
    rebalance_json(request_json).map_err(|e| JsValue::from_str(&e))
}
