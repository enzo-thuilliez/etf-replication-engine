# syntax=docker/dockerfile:1
# The terminal agent. It starts mcp-server itself over stdio, so the image carries the binary.
# Build from the repository root:
#   docker build -f src/agent/Dockerfile -t etf-replication-engine/agent .
# Run it interactively with the Azure settings in the environment (never baked in):
#   docker run --rm -it --env-file <your dotenv file> etf-replication-engine/agent

# mcp-server, built as in mcp-server/Dockerfile (HiGHS needs cmake, a C++ compiler, libclang).
FROM rust:1-bookworm AS server
# Unpinned on purpose: the base image tag fixes the Debian release, Dependabot bumps it.
# hadolint ignore=DL3008
RUN apt-get update \
    && apt-get install -y --no-install-recommends cmake libclang-dev \
    && rm -rf /var/lib/apt/lists/*
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY engine engine
COPY mcp-server mcp-server
# Every workspace member must be present for cargo to load the workspace.
COPY engine-wasm engine-wasm
COPY data data
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/target \
    cargo build --release --locked -p mcp-server \
    && cp target/release/mcp-server /usr/local/bin/mcp-server

# The agent: the locked dependencies first (cached while uv.lock is unchanged), then the code.
FROM python:3.13-slim-bookworm AS runtime
COPY --from=ghcr.io/astral-sh/uv:0.11 /uv /usr/local/bin/uv
ENV UV_COMPILE_BYTECODE=1 \
    UV_LINK_MODE=copy \
    UV_PYTHON_DOWNLOADS=never \
    PATH="/app/.venv/bin:$PATH"
WORKDIR /app
COPY pyproject.toml uv.lock ./
RUN --mount=type=cache,target=/root/.cache/uv \
    uv sync --locked --no-dev --no-install-project
COPY README.md ./
COPY src src
RUN --mount=type=cache,target=/root/.cache/uv \
    uv sync --locked --no-dev
COPY --from=server /usr/local/bin/mcp-server /usr/local/bin/mcp-server
RUN useradd --system --uid 10001 --user-group --no-create-home agent
USER 10001:10001
ENV MCP_SERVER_COMMAND=/usr/local/bin/mcp-server
ENTRYPOINT ["python", "-m", "agent"]
