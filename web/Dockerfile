# syntax=docker/dockerfile:1
# The dashboard as static files behind nginx, which forwards /api/* to the HTTP API the way the
# Vite dev server does. Build from web/:
#   docker build -t etf-replication-engine/web web
# Run with API_UPSTREAM pointing at the API (default http://api:8080, the compose service).

FROM node:22-bookworm-slim AS build
# The same pnpm major as CI (pnpm/action-setup, version 12).
RUN npm install --global pnpm@12
WORKDIR /web
COPY package.json pnpm-lock.yaml pnpm-workspace.yaml ./
RUN pnpm install --frozen-lockfile
COPY . .
RUN pnpm run build

# nginx-unprivileged runs as a non-root user and listens on 8080.
FROM nginxinc/nginx-unprivileged:1-alpine AS runtime
ENV API_UPSTREAM=http://api:8080 \
    AGENT_UPSTREAM=http://agent-api:8090
# The image's entrypoint renders /etc/nginx/templates/*.template into conf.d with envsubst,
# replacing only variables set in the environment (so nginx's own $uri is left alone).
COPY nginx/default.conf.template /etc/nginx/templates/default.conf.template
COPY --from=build /web/dist /usr/share/nginx/html
EXPOSE 8080
