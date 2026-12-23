//! Server entrypoint.
//!
//! - `mcp-server` serves the three tools as MCP over stdio (for MCP clients, which start it as
//!   a child process). stdout carries the protocol, so diagnostics go to stderr only.
//! - `mcp-server http [--port N]` serves the same operations as an HTTP API on
//!   `127.0.0.1:N` (default 8080), for the dashboard.

use std::net::{Ipv4Addr, SocketAddr};
use std::process::ExitCode;
use std::sync::Arc;

use engine::Dataset;
use mcp_server::{http, ReplicationServer};
use rmcp::transport::stdio;
use rmcp::ServiceExt;

const DEFAULT_PORT: u16 = 8080;
const USAGE: &str = "usage: mcp-server            MCP over stdio\n       mcp-server http [--port N]   HTTP API on 127.0.0.1 (default port 8080)";

#[tokio::main]
async fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        [] => serve_mcp().await,
        ["http"] => serve_http(DEFAULT_PORT).await,
        ["http", "--port", port] => match port.parse() {
            Ok(port) => serve_http(port).await,
            Err(_) => Err(format!("invalid port {port:?}\n{USAGE}")),
        },
        ["--help" | "-h"] => {
            println!("{USAGE}");
            Ok(())
        }
        _ => Err(USAGE.to_owned()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("mcp-server: {message}");
            ExitCode::FAILURE
        }
    }
}

fn load() -> Result<Arc<Dataset>, String> {
    Dataset::builtin()
        .map(Arc::new)
        .map_err(|e| format!("cannot load the dataset: {e}"))
}

async fn serve_mcp() -> Result<(), String> {
    let service = ReplicationServer::shared(load()?)
        .serve(stdio())
        .await
        .map_err(|e| format!("cannot start the MCP session: {e}"))?;
    service
        .waiting()
        .await
        .map(|_| ())
        .map_err(|e| format!("the MCP session ended with an error: {e}"))
}

async fn serve_http(port: u16) -> Result<(), String> {
    let app = http::router(load()?);
    let address = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    let listener = tokio::net::TcpListener::bind(address)
        .await
        .map_err(|e| format!("cannot bind {address}: {e}"))?;
    eprintln!("mcp-server: HTTP API on http://{address}");
    axum::serve(listener, app)
        .await
        .map_err(|e| format!("HTTP server error: {e}"))
}
