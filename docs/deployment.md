# Running with Docker

The same programs as in local development, as images: the HTTP API, the dashboard, the agent
chat service behind the dashboard's chat panel, and the terminal agent. [DECISIONS.md](../DECISIONS.md) (0002) records why they are built this way.

## Quick start

```bash
make docker-up      # docker compose up --build -d
```

- Dashboard: <http://127.0.0.1:8081>
- HTTP API: <http://127.0.0.1:8080> (for example `curl http://127.0.0.1:8080/securities`)

```bash
make docker-agent   # docker compose run --rm --build agent: terminal chat
make docker-down    # stop and remove the containers
```

The agent (both the chat service and the terminal chat) reads the Azure OpenAI settings from the
dotenv file at the repository root, the same file `make run-agent` uses (copy `.env.example`).
Without it, the agent exits and names the missing variables (`docker compose logs agent-api`),
the chat panel says the agent is unavailable, and the API and the dashboard keep working: they
need no settings.

The first build compiles HiGHS from source and takes a few minutes; later builds reuse the
BuildKit cache.

## Services

| Service | Image | Dockerfile | Port on the host | Notes |
| --- | --- | --- | --- | --- |
| `api` | `etf-replication-engine/api` | `mcp-server/Dockerfile` | `127.0.0.1:8080` | `mcp-server http --host 0.0.0.0 --port 8080`; healthcheck on `GET /securities` |
| `web` | `etf-replication-engine/web` | `web/Dockerfile` | `127.0.0.1:8081` | nginx serves the build and forwards `/api/*` to `API_UPSTREAM` (default `http://api:8080`); starts once `api` is healthy |
| `agent-api` | `etf-replication-engine/agent` | `src/agent/Dockerfile` | none | the chat service (`python -m agent.server`, port 8090 on the compose network only), reached through the web service's `/agent/*`; healthcheck on `GET /health`; retried 3 times if it exits |
| `agent` | `etf-replication-engine/agent` | `src/agent/Dockerfile` | none | profile `agent`, so `docker compose up` does not start it; carries its own `mcp-server` and starts it over stdio |

All of them run as non-root users. The API image also speaks MCP over stdio, for an MCP client
that can start a container:

```bash
docker run --rm -i etf-replication-engine/api mcp-server
```

## Configuration

| Variable | Used by | Default | Meaning |
| --- | --- | --- | --- |
| `API_UPSTREAM` | `web` | `http://api:8080` | Where nginx sends `/api/*` (the API's base URL, no trailing slash) |
| `AGENT_UPSTREAM` | `web` | `http://agent-api:8090` | Where nginx sends `/agent/*`, resolved per request so nginx starts without it |
| `AZURE_OPENAI_*` | `agent`, `agent-api` | none | The four Azure OpenAI settings ([agent.md](agent.md)) |
| `MCP_SERVER_COMMAND` | `agent`, `agent-api` | `/usr/local/bin/mcp-server` | The bundled server; no need to change it |

Settings are read at run time only: no image contains a key.

## What this is, and what it is not

It is a reproducible way to run the whole project on one machine. It is not a production
deployment:

- **No auth, no TLS** on the API or the dashboard (SPECS §5). Both ports are published on
  `127.0.0.1` only. Do not publish them on another interface or put them behind a public
  proxy as they are.
- **Synthetic data**, embedded in the binary at build time (SPECS §3).
- **No persistence**: the tools are stateless, so no volume is needed.
- **Built, not published**: CI builds the three images on every PR but pushes none of them.

## CI

The `Docker images` job runs hadolint and builds each image with BuildKit (GitHub Actions
cache, never pushed). The `Compose file` job validates `docker-compose.yml`. Both are part of
`ci-pass`. Dependabot bumps the base images weekly.
