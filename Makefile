.DEFAULT_GOAL := help

.PHONY: help check build test lint fmt gen-types run-engine run-mcp run-api run-web run-agent eval docker-up docker-down docker-agent wasm

help: ## Show this help
	@grep -E '^[a-zA-Z_-]+:.*?## .*$$' $(MAKEFILE_LIST) | sort | awk 'BEGIN {FS = ":.*?## "}; {printf "  \033[36m%-14s\033[0m %s\n", $$1, $$2}'

check: lint test ## Everything CI checks: run before every PR

build: ## Build the Rust workspace
	cargo build --workspace

test: ## Run all tests (Rust workspace, Python, web)
	cargo test --workspace
	uv run pytest
	cd web && pnpm test

lint: ## Lint everything (Rust, Python, web)
	cargo clippy --workspace --all-targets -- -D warnings
	cargo fmt --all -- --check
	uv run ruff check .
	cd web && pnpm run lint

gen-types: ## Regenerate web/src/types from the engine's Rust structs (ts-rs)
	cargo test -p engine --features ts
	cargo test -p mcp-server --features ts

fmt: ## Auto-format everything
	cargo fmt --all
	uv run ruff format .
	cd web && pnpm exec prettier --write .

run-engine: ## Run the engine crate directly (dev/debug entrypoint, once implemented)
	cargo run -p engine

run-mcp: ## Run the MCP server over stdio (for MCP clients)
	cargo run -p mcp-server

run-api: ## Run the HTTP API on 127.0.0.1:8080 (same engine functions as the MCP tools)
	cargo run -p mcp-server -- http

run-web: ## Run the web dashboard (Vite dev server)
	cd web && pnpm run dev

run-agent: ## Chat with the agent in the terminal (needs the Azure OpenAI variables)
	uv run python -m agent

eval: ## Score the agent on the golden scenarios (needs the Azure OpenAI variables)
	uv run python -m agent.evals

docker-up: ## Build and start the API (127.0.0.1:8080) and the dashboard (127.0.0.1:8081) in Docker
	docker compose up --build -d

docker-down: ## Stop the Docker services
	docker compose down

docker-agent: ## Chat with the agent in Docker (Azure settings from your dotenv file)
	docker compose run --rm --build agent

wasm: ## Build the engine's tracking error and rebalance for the browser (engine-wasm, wasm32)
	cargo build -p engine-wasm --target wasm32-unknown-unknown --release
