# syntax=docker/dockerfile:1
# Combined versioned image: MacOS Web Shell (Frontend dist + Rust Shell/Workspace backend)
# Image: ghcr.io/md-faizal/macos-shell:latest
# Strictly separate from the headless ERP+CRM backend (`ghcr.io/md-faizal/erp-crm-core:latest`).

FROM node:22-slim AS frontend-builder
WORKDIR /web
COPY package.json package-lock.json vite.config.js ./
RUN --mount=type=cache,target=/root/.npm \
    PUPPETEER_SKIP_DOWNLOAD=true npm ci
COPY apps/web-desktop ./apps/web-desktop
COPY packages ./packages
RUN npm run build

FROM rust:1-slim-bookworm AS rust-builder
WORKDIR /src
COPY services/shell-workspace-core ./services/shell-workspace-core
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/usr/local/cargo/git \
    --mount=type=cache,target=/src/services/shell-workspace-core/target \
    cargo build --release --manifest-path services/shell-workspace-core/Cargo.toml --bin shell-workspace-server \
    && cp /src/services/shell-workspace-core/target/release/shell-workspace-server /usr/local/bin/macos-shell-server

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates curl && rm -rf /var/lib/apt/lists/*
WORKDIR /app

COPY --from=rust-builder /usr/local/bin/macos-shell-server /usr/local/bin/macos-shell-server
COPY --from=frontend-builder /web/dist /app/public
COPY storage/wallpapers/builtin/tahoe-beach-2 /app/public/storage/wallpapers/builtin/tahoe-beach-2

ENV SHELL_HOST=0.0.0.0 \
    SHELL_PORT=4200 \
    SHELL_STATIC_DIR=/app/public \
    SHELL_DATABASE_URL=file:/app/database/macos_shell.db

VOLUME ["/app/database"]
EXPOSE 4200

HEALTHCHECK --interval=10s --timeout=3s --retries=5 \
  CMD curl -fsS http://127.0.0.1:4200/health || exit 1

CMD ["macos-shell-server"]
