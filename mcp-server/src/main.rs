//! MCP server entrypoint: serves the three tools over stdio.
//!
//! stdout carries the MCP protocol, so diagnostics go to stderr only.
//!
//! TODO(#8): serve the same `engine` functions over an axum HTTP API for the dashboard.

use std::process::ExitCode;

use engine::Dataset;
use mcp_server::ReplicationServer;
use rmcp::transport::stdio;
use rmcp::ServiceExt;

#[tokio::main]
async fn main() -> ExitCode {
    let data = match Dataset::builtin() {
        Ok(data) => data,
        Err(error) => {
            eprintln!("mcp-server: cannot load the dataset: {error}");
            return ExitCode::FAILURE;
        }
    };
    let service = match ReplicationServer::new(data).serve(stdio()).await {
        Ok(service) => service,
        Err(error) => {
            eprintln!("mcp-server: cannot start the MCP session: {error}");
            return ExitCode::FAILURE;
        }
    };
    if let Err(error) = service.waiting().await {
        eprintln!("mcp-server: the MCP session ended with an error: {error}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}
