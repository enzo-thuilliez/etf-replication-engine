# syntax=docker/dockerfile:1
# The HTTP API of mcp-server. Build from the repository root:
#   docker build -f mcp-server/Dockerfile -t etf-replication-engine/api .
# The image also speaks MCP over stdio: docker run --rm -i etf-replication-engine/api mcp-server

# Build stage: HiGHS is compiled from source by good_lp, which needs cmake and a C++ compiler,
# and its bindings are generated with bindgen, which needs libclang.
FROM rust:1-bookworm AS build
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

# Runtime stage: the slim image already has the C++ runtime HiGHS links against (libstdc++,
# libgcc_s), and the dataset is embedded in the binary.
FROM debian:bookworm-slim AS runtime
RUN useradd --system --uid 10001 --user-group --no-create-home app
COPY --from=build /usr/local/bin/mcp-server /usr/local/bin/mcp-server
USER 10001:10001
EXPOSE 8080
# No curl in the image: bash asks for the securities list over /dev/tcp and checks for a 200.
HEALTHCHECK --interval=10s --timeout=3s --start-period=5s --retries=3 \
    CMD ["bash", "-c", "exec 3<>/dev/tcp/127.0.0.1/8080 && printf 'GET /securities HTTP/1.0\\r\\n\\r\\n' >&3 && head -n1 <&3 | grep -q ' 200 '"]
# 0.0.0.0 inside the container's own network; publish the port on the host's 127.0.0.1 only.
CMD ["mcp-server", "http", "--host", "0.0.0.0", "--port", "8080"]
