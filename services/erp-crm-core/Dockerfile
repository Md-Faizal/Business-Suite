# syntax=docker/dockerfile:1
# Multi-stage minimal production image for the headless ERP+CRM Rust backend
FROM rust:1-slim-bookworm AS builder

RUN apt-get update && apt-get install -y --no-install-recommends cmake pkg-config clang libclang-dev && rm -rf /var/lib/apt/lists/*
WORKDIR /src
COPY packages/suite-core ./packages/suite-core
COPY services/erp-crm-core ./services/erp-crm-core

RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/usr/local/cargo/git \
    --mount=type=cache,target=/src/services/erp-crm-core/target \
    cargo build --release --manifest-path services/erp-crm-core/Cargo.toml --bin erp-crm-server \
    && cp /src/services/erp-crm-core/target/release/erp-crm-server /usr/local/bin/erp-crm-server

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates curl && rm -rf /var/lib/apt/lists/*
WORKDIR /app

COPY --from=builder /usr/local/bin/erp-crm-server /usr/local/bin/erp-crm-server

ENV NODE_ENV=production \
    ERP_HOST=0.0.0.0 \
    ERP_PORT=4100 \
    TURSO_DATABASE_URL=file:/app/database/erp_core.db

VOLUME ["/app/database"]
EXPOSE 4100

HEALTHCHECK --interval=10s --timeout=3s --retries=5 \
  CMD curl -fsS http://127.0.0.1:4100/health || exit 1

CMD ["erp-crm-server"]
