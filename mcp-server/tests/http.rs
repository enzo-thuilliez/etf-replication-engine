//! One test per HTTP route, driving the axum router directly (no socket), plus error statuses.

// Test-only crate: clippy's allow-expect-in-tests covers #[test] functions, not their helpers.
#![allow(clippy::expect_used)]

use std::sync::Arc;

use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use engine::Dataset;
use http_body_util::BodyExt;
use mcp_server::http::router;
use serde_json::{json, Value};
use tower::ServiceExt;

async fn send(request: Request<Body>) -> (StatusCode, Value) {
    let app = router(Arc::new(Dataset::builtin().expect("builtin dataset")));
    let response = app.oneshot(request).await.expect("response");
    let status = response.status();
    let bytes = response
        .into_body()
        .collect()
        .await
        .expect("body")
        .to_bytes();
    let json = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, json)
}

async fn post(path: &str, body: &Value) -> (StatusCode, Value) {
    let request = Request::post(path)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(body.to_string()))
        .expect("request");
    send(request).await
}

async fn get(path: &str) -> (StatusCode, Value) {
    send(Request::get(path).body(Body::empty()).expect("request")).await
}

#[tokio::test]
async fn optimize_basket_route() {
    let (status, body) = post(
        "/optimize_basket",
        &json!({"index_id": "us_large_cap_30", "constraints": {"max_positions": 10}}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["feasible"], json!(true));
    assert!(
        body["basket"]["positions"]
            .as_array()
            .expect("positions")
            .len()
            <= 10
    );
    assert!(body["expected_tracking_error_bps"].as_f64().expect("te") > 0.0);
}

#[tokio::test]
async fn compute_tracking_error_route() {
    let (status, body) = post(
        "/compute_tracking_error",
        &json!({
            "index_id": "us_large_cap_30",
            "basket": {"positions": [{"ticker": "MSFT", "weight": 1.0}]}
        }),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(body["tracking_error_bps"].as_f64().expect("te") > 0.0);
    // MSFT alone: Information Technology goes from 34% of the index to 100% of the basket.
    let tech = body["active_weight_by_sector"]["Information Technology"]
        .as_f64()
        .expect("tech");
    assert!((tech - 0.66).abs() < 1e-12, "{tech}");
}

#[tokio::test]
async fn simulate_rebalance_route() {
    let (status, body) = post(
        "/simulate_rebalance",
        &json!({
            "current_basket": {"positions": [{"ticker": "JPM", "weight": 1.0}]},
            "target_basket": {"positions": [{"ticker": "JPM", "weight": 0.75}, {"ticker": "BAC", "weight": 0.25}]},
            "constraints": {"transaction_cost_bps": 8.0}
        }),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["trades"].as_array().expect("trades").len(), 2);
    assert!((body["turnover"].as_f64().expect("turnover") - 0.25).abs() < 1e-12);
    assert!((body["total_cost_bps"].as_f64().expect("cost") - 2.0).abs() < 1e-12);
}

#[tokio::test]
async fn infeasible_optimize_is_200_with_a_reason() {
    let (status, body) = post(
        "/optimize_basket",
        &json!({"index_id": "us_large_cap_30", "constraints": {"max_weight": 0.01}}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["feasible"], json!(false));
    assert!(body["infeasible_reason"].is_string());
}

#[tokio::test]
async fn engine_errors_are_422_with_the_tool_error() {
    let (status, body) = post("/optimize_basket", &json!({"index_id": "sp500"})).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body, json!({"kind": "unknown_index", "index_id": "sp500"}));

    let (status, body) = post(
        "/simulate_rebalance",
        &json!({
            "current_basket": {"positions": [{"ticker": "JPM", "weight": 0.5}]},
            "target_basket": {"positions": [{"ticker": "JPM", "weight": 1.0}]}
        }),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body["kind"], json!("invalid_basket"));
}

#[tokio::test]
async fn malformed_requests_are_rejected_with_a_json_request_error() {
    let (status, body) = post(
        "/compute_tracking_error",
        &json!({"index_id": "us_large_cap_30"}),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body["kind"], json!("invalid_request"));
    assert!(body["reason"]
        .as_str()
        .expect("reason")
        .contains("missing field `basket`"));

    let request = Request::post("/optimize_basket")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from("{not json"))
        .expect("request");
    let (status, body) = send(request).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["kind"], json!("invalid_request"));

    let request = Request::post("/simulate_rebalance")
        .body(Body::from("{}"))
        .expect("request");
    let (status, body) = send(request).await;
    assert_eq!(status, StatusCode::UNSUPPORTED_MEDIA_TYPE);
    assert_eq!(body["kind"], json!("invalid_request"));
}

#[tokio::test]
async fn index_route_returns_the_weighted_constituents() {
    let (status, body) = get("/indices/us_large_cap_30").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["id"], json!("us_large_cap_30"));
    assert_eq!(body["history_days"], json!(252));
    let constituents = body["constituents"].as_array().expect("constituents");
    assert_eq!(constituents.len(), 30);
    assert_eq!(constituents[0], json!({"ticker": "AAPL", "weight": 0.12}));
    let total: f64 = constituents
        .iter()
        .map(|c| c["weight"].as_f64().expect("weight"))
        .sum();
    assert!((total - 1.0).abs() < 1e-9, "{total}");
}

#[tokio::test]
async fn unknown_index_is_422_with_the_tool_error() {
    let (status, body) = get("/indices/sp500").await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body, json!({"kind": "unknown_index", "index_id": "sp500"}));
}

#[tokio::test]
async fn securities_route_returns_the_universe() {
    let (status, body) = get("/securities").await;
    assert_eq!(status, StatusCode::OK);
    let securities = body.as_array().expect("securities");
    assert_eq!(securities.len(), 30);
    let msft = securities
        .iter()
        .find(|s| s["ticker"] == json!("MSFT"))
        .expect("MSFT");
    assert_eq!(msft["sector"], json!("Information Technology"));
    assert!(msft["name"].is_string());
}
