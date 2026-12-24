//! Integration test: a real MCP client talks to the server over an in-memory pipe and calls each
//! tool once, plus the error and infeasible paths.

// Test-only crate: clippy's allow-expect-in-tests covers #[test] functions, not their helpers.
#![allow(clippy::expect_used, clippy::panic)]

use engine::Dataset;
use mcp_server::ReplicationServer;
use rmcp::model::{CallToolRequestParams, CallToolResult};
use rmcp::service::RunningService;
use rmcp::{RoleClient, ServiceExt};
use serde_json::{json, Value};

async fn connect() -> RunningService<RoleClient, ()> {
    let (server_end, client_end) = tokio::io::duplex(64 * 1024);
    let server = ReplicationServer::new(Dataset::builtin().expect("builtin dataset"));
    tokio::spawn(async move {
        let running = server.serve(server_end).await.expect("server starts");
        let _ = running.waiting().await;
    });
    ().serve(client_end).await.expect("client connects")
}

async fn call(
    client: &RunningService<RoleClient, ()>,
    tool: &'static str,
    args: Value,
) -> CallToolResult {
    let Value::Object(arguments) = args else {
        panic!("arguments must be a JSON object");
    };
    client
        .peer()
        .call_tool(CallToolRequestParams::new(tool).with_arguments(arguments))
        .await
        .expect("tool call")
}

fn structured(result: &CallToolResult) -> &Value {
    result
        .structured_content
        .as_ref()
        .expect("structured content")
}

#[tokio::test]
async fn lists_the_three_tools_with_input_schemas() {
    let client = connect().await;
    let tools = client.peer().list_all_tools().await.expect("list tools");
    let mut names: Vec<&str> = tools.iter().map(|t| t.name.as_ref()).collect();
    names.sort_unstable();
    assert_eq!(
        names,
        [
            "compute_tracking_error",
            "optimize_basket",
            "simulate_rebalance"
        ]
    );
    let optimize = tools
        .iter()
        .find(|t| t.name == "optimize_basket")
        .expect("optimize_basket");
    let properties = optimize.input_schema["properties"]
        .as_object()
        .expect("properties");
    for field in ["index_id", "universe", "constraints", "current_basket"] {
        assert!(properties.contains_key(field), "missing {field}");
    }
    assert!(optimize
        .description
        .as_deref()
        .is_some_and(|d| d.contains("feasible")));
    client.cancel().await.expect("shutdown");
}

#[tokio::test]
async fn optimize_basket_returns_a_basket_and_its_tracking_error() {
    let client = connect().await;
    let result = call(
        &client,
        "optimize_basket",
        json!({"index_id": "us_large_cap_30", "constraints": {"max_weight": 0.08}}),
    )
    .await;
    assert_ne!(result.is_error, Some(true));
    let body = structured(&result);
    assert_eq!(body["feasible"], json!(true));
    assert!(body["expected_tracking_error_bps"].as_f64().expect("te") > 0.0);
    assert_eq!(
        body["basket"]["positions"]
            .as_array()
            .expect("positions")
            .len(),
        30
    );
    client.cancel().await.expect("shutdown");
}

#[tokio::test]
async fn infeasible_optimize_is_a_normal_result_with_a_reason() {
    let client = connect().await;
    let result = call(
        &client,
        "optimize_basket",
        json!({"index_id": "us_large_cap_30", "constraints": {"max_weight": 0.1, "max_positions": 5}}),
    )
    .await;
    assert_ne!(result.is_error, Some(true));
    let body = structured(&result);
    assert_eq!(body["feasible"], json!(false));
    assert!(body["infeasible_reason"]
        .as_str()
        .expect("reason")
        .starts_with("max_positions=5 × max_weight=0.1"));
    client.cancel().await.expect("shutdown");
}

#[tokio::test]
async fn compute_tracking_error_returns_figures_and_sectors() {
    let client = connect().await;
    let result = call(
        &client,
        "compute_tracking_error",
        json!({
            "index_id": "us_large_cap_30",
            "basket": {"positions": [{"ticker": "AAPL", "weight": 0.5}, {"ticker": "XOM", "weight": 0.5}]},
            "lookback_days": 60
        }),
    )
    .await;
    assert_ne!(result.is_error, Some(true));
    let body = structured(&result);
    assert!(body["tracking_error_bps"].as_f64().expect("te") > 0.0);
    assert!(body["index_volatility_bps"].as_f64().expect("vol") > 0.0);
    assert_eq!(
        body["active_weight_by_sector"]
            .as_object()
            .expect("sectors")
            .len(),
        10
    );
    client.cancel().await.expect("shutdown");
}

#[tokio::test]
async fn simulate_rebalance_returns_trades_turnover_and_cost() {
    let client = connect().await;
    let result = call(
        &client,
        "simulate_rebalance",
        json!({
            "current_basket": {"positions": [{"ticker": "AAPL", "weight": 1.0}]},
            "target_basket": {"positions": [{"ticker": "AAPL", "weight": 0.6}, {"ticker": "MSFT", "weight": 0.4}]},
            "constraints": {"transaction_cost_bps": 10.0}
        }),
    )
    .await;
    assert_ne!(result.is_error, Some(true));
    let body = structured(&result);
    assert_eq!(
        body["trades"],
        json!([
            {"ticker": "AAPL", "direction": "sell", "delta_weight": 0.4},
            {"ticker": "MSFT", "direction": "buy", "delta_weight": 0.4}
        ])
    );
    assert!((body["turnover"].as_f64().expect("turnover") - 0.4).abs() < 1e-12);
    assert!((body["total_cost_bps"].as_f64().expect("cost") - 4.0).abs() < 1e-12);
    client.cancel().await.expect("shutdown");
}

#[tokio::test]
async fn tool_errors_are_structured_tool_results() {
    let client = connect().await;
    let result = call(
        &client,
        "compute_tracking_error",
        json!({"index_id": "us_large_cap_30", "basket": {"positions": [{"ticker": "ZZZZ", "weight": 1.0}]}}),
    )
    .await;
    assert_eq!(result.is_error, Some(true));
    assert_eq!(
        structured(&result),
        &json!({"kind": "unknown_ticker", "ticker": "ZZZZ"})
    );

    let result = call(&client, "optimize_basket", json!({"index_id": "sp500"})).await;
    assert_eq!(result.is_error, Some(true));
    assert_eq!(
        structured(&result),
        &json!({"kind": "unknown_index", "index_id": "sp500"})
    );
    client.cancel().await.expect("shutdown");
}
