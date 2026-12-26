# Minimal multi-stage image for shell-workspace-core (notes, calendar, reminders, desktop state)
FROM rust:1.85-slim-bookworm AS builder
WORKDIR /src
COPY services/shell-workspace-core ./services/shell-workspace-core
RUN cargo build --release --manifest-path services/shell-workspace-core/Cargo.toml --bin shell-workspace-server

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates curl && rm -rf /var/lib/apt/lists/*
WORKDIR /app
COPY --from=builder /src/services/shell-workspace-core/target/release/shell-workspace-server /usr/local/bin/shell-workspace-server

ENV SHELL_HOST=0.0.0.0 \
    SHELL_PORT=4200 \
    SHELL_DATABASE_URL=file:/app/database/shell_workspace.db

VOLUME ["/app/database"]
EXPOSE 4200

HEALTHCHECK --interval=10s --timeout=3s --retries=5 \
  CMD curl -fsS http://127.0.0.1:4200/health || exit 1

CMD ["shell-workspace-server"]
