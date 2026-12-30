//! Server entrypoint.
//!
//! - `mcp-server` serves the three tools as MCP over stdio (for MCP clients, which start it as
//!   a child process). stdout carries the protocol, so diagnostics go to stderr only.
//! - `mcp-server http [--host ADDR] [--port N]` serves the same operations as an HTTP API on
//!   `ADDR:N` (default `127.0.0.1:8080`), for the dashboard. A container passes
//!   `--host 0.0.0.0` so that a published port reaches it.

use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::process::ExitCode;
use std::sync::Arc;

use engine::Dataset;
use mcp_server::{http, ReplicationServer};
use rmcp::transport::stdio;
use rmcp::ServiceExt;

const DEFAULT_PORT: u16 = 8080;
const USAGE: &str = "usage: mcp-server                                MCP over stdio\n       mcp-server http [--host ADDR] [--port N]   HTTP API (default 127.0.0.1:8080)";

/// What the command line asks for.
#[derive(Debug, PartialEq, Eq)]
enum Command {
    Mcp,
    Http(SocketAddr),
    Help,
}

/// Parses the arguments after the program name. `--host` and `--port` may come in any order,
/// each at most once.
fn parse(args: &[&str]) -> Result<Command, String> {
    match args {
        [] => return Ok(Command::Mcp),
        ["--help" | "-h"] => return Ok(Command::Help),
        ["http", ..] => {}
        _ => return Err(USAGE.to_owned()),
    }
    let mut host: Option<IpAddr> = None;
    let mut port: Option<u16> = None;
    let mut rest = &args[1..];
    while let [flag, value, tail @ ..] = rest {
        match *flag {
            "--host" if host.is_none() => {
                host = Some(
                    value
                        .parse()
                        .map_err(|_| format!("invalid host {value:?}\n{USAGE}"))?,
                );
            }
            "--port" if port.is_none() => {
                port = Some(
                    value
                        .parse()
                        .map_err(|_| format!("invalid port {value:?}\n{USAGE}"))?,
                );
            }
            _ => return Err(USAGE.to_owned()),
        }
        rest = tail;
    }
    if !rest.is_empty() {
        return Err(USAGE.to_owned());
    }
    Ok(Command::Http(SocketAddr::new(
        host.unwrap_or(IpAddr::V4(Ipv4Addr::LOCALHOST)),
        port.unwrap_or(DEFAULT_PORT),
    )))
}

#[tokio::main]
async fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let result = match parse(&args) {
        Ok(Command::Mcp) => serve_mcp().await,
        Ok(Command::Http(address)) => serve_http(address).await,
        Ok(Command::Help) => {
            println!("{USAGE}");
            Ok(())
        }
        Err(message) => Err(message),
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

async fn serve_http(address: SocketAddr) -> Result<(), String> {
    let app = http::router(load()?);
    let listener = tokio::net::TcpListener::bind(address)
        .await
        .map_err(|e| format!("cannot bind {address}: {e}"))?;
    eprintln!("mcp-server: HTTP API on http://{address}");
    axum::serve(listener, app)
        .await
        .map_err(|e| format!("HTTP server error: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn http(address: &str) -> Command {
        Command::Http(address.parse().unwrap())
    }

    #[test]
    fn no_arguments_serve_mcp() {
        assert_eq!(parse(&[]), Ok(Command::Mcp));
    }

    #[test]
    fn http_defaults_to_localhost_8080() {
        assert_eq!(parse(&["http"]), Ok(http("127.0.0.1:8080")));
    }

    #[test]
    fn http_takes_host_and_port_in_any_order() {
        assert_eq!(
            parse(&["http", "--host", "0.0.0.0"]),
            Ok(http("0.0.0.0:8080"))
        );
        assert_eq!(
            parse(&["http", "--port", "9000"]),
            Ok(http("127.0.0.1:9000"))
        );
        assert_eq!(
            parse(&["http", "--port", "9000", "--host", "0.0.0.0"]),
            Ok(http("0.0.0.0:9000"))
        );
        assert_eq!(parse(&["http", "--host", "::1"]), Ok(http("[::1]:8080")));
    }

    #[test]
    fn bad_arguments_are_usage_errors() {
        let invalid_host = parse(&["http", "--host", "localhost"]).unwrap_err();
        assert!(invalid_host.starts_with("invalid host \"localhost\""));
        assert!(parse(&["http", "--port", "99999"])
            .unwrap_err()
            .starts_with("invalid port"));
        for args in [
            &["http", "--host"][..],
            &["http", "--host", "0.0.0.0", "--host", "::1"],
            &["http", "--verbose", "1"],
            &["serve"],
        ] {
            assert!(parse(args).unwrap_err().starts_with("usage:"), "{args:?}");
        }
    }
}
