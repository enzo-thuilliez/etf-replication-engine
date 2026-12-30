//! The WASM entry points must give exactly what the native engine gives for the same request.
//! Compared as JSON text: the serialization is deterministic (struct fields in order, sector
//! maps sorted), and text equality is exact where re-parsed floats may not be.

// Test-only crate: clippy's allow-expect-in-tests covers #[test] functions, not their helpers.
#![allow(clippy::expect_used)]

use engine::{compute_tracking_error, simulate_rebalance, Dataset};
use engine_wasm::{rebalance_json, tracking_error_json};
use serde_json::{json, Value};

fn parse(text: &str) -> Value {
    serde_json::from_str(text).expect("valid JSON")
}

#[test]
fn tracking_error_matches_the_native_engine() {
    let request = json!({
        "index_id": "us_large_cap_30",
        "basket": {"positions": [
            {"ticker": "AAPL", "weight": 0.4},
            {"ticker": "MSFT", "weight": 0.35},
            {"ticker": "XOM", "weight": 0.25}
        ]},
        "lookback_days": 60
    });
    let data = Dataset::builtin().expect("builtin dataset");
    let native = compute_tracking_error(&data, &serde_json::from_value(request.clone()).unwrap())
        .expect("native result");
    let wasm = tracking_error_json(&request.to_string()).expect("wasm result");
    assert_eq!(wasm, serde_json::to_string(&native).unwrap());
}

#[test]
fn rebalance_matches_the_native_engine() {
    let request = json!({
        "current_basket": {"positions": [
            {"ticker": "AAPL", "weight": 0.5},
            {"ticker": "XOM", "weight": 0.5}
        ]},
        "target_basket": {"positions": [
            {"ticker": "AAPL", "weight": 0.3},
            {"ticker": "MSFT", "weight": 0.3},
            {"ticker": "JPM", "weight": 0.4}
        ]},
        "constraints": {"transaction_cost_bps": 10.0}
    });
    let data = Dataset::builtin().expect("builtin dataset");
    let native = simulate_rebalance(&data, &serde_json::from_value(request.clone()).unwrap())
        .expect("native result");
    let wasm = rebalance_json(&request.to_string()).expect("wasm result");
    assert_eq!(wasm, serde_json::to_string(&native).unwrap());
    // A hand-checkable figure: |Δ| = 0.2 + 0.5 + 0.3 + 0.4 = 1.4, so turnover 0.7, cost 7 bps.
    let wasm = parse(&wasm);
    assert!((wasm["turnover"].as_f64().unwrap() - 0.7).abs() < 1e-12);
    assert!((wasm["total_cost_bps"].as_f64().unwrap() - 7.0).abs() < 1e-9);
}

#[test]
fn engine_errors_come_back_as_their_json() {
    let request = json!({
        "index_id": "us_large_cap_30",
        "basket": {"positions": [{"ticker": "NOPE", "weight": 1.0}]}
    });
    let error = parse(&tracking_error_json(&request.to_string()).unwrap_err());
    assert_eq!(error["kind"], "unknown_ticker");
}

#[test]
fn a_body_that_is_not_the_request_type_is_invalid_request() {
    let error = parse(&rebalance_json("{\"current_basket\": 3}").unwrap_err());
    assert_eq!(error["kind"], "invalid_request");
    assert!(error["reason"].as_str().unwrap().contains("invalid type"));
}
