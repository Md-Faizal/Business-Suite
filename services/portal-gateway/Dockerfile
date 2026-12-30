# Minimal API-only gateway image — customer-portal static files are deployed separately to host Nginx.
FROM rust:1-slim-bookworm AS builder
WORKDIR /src
COPY services/portal-gateway ./services/portal-gateway
RUN cargo build --release --manifest-path services/portal-gateway/Cargo.toml

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates curl && rm -rf /var/lib/apt/lists/*
WORKDIR /app
COPY --from=builder /src/services/portal-gateway/target/release/portal-gateway /usr/local/bin/portal-gateway

ENV PORTAL_PORT=3005 \
    UPSTREAM_API_URL=http://erp-crm-blue:4100

EXPOSE 3005
HEALTHCHECK --interval=10s --timeout=3s --retries=5 \
  CMD curl -fsS http://127.0.0.1:3005/health || exit 1
CMD ["portal-gateway"]
