# Minimal runtime image — binary is compiled on the CI runner with Swatinem/rust-cache@v2.
FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates curl && rm -rf /var/lib/apt/lists/*
WORKDIR /app

COPY services/erp-crm-core/erp-crm-server /usr/local/bin/erp-crm-server

ENV NODE_ENV=production \
    ERP_HOST=0.0.0.0 \
    ERP_PORT=4100 \
    TURSO_DATABASE_URL=file:/app/database/erp_core.db

VOLUME ["/app/database"]
EXPOSE 4100

HEALTHCHECK --interval=10s --timeout=3s --retries=5 \
  CMD curl -fsS http://127.0.0.1:4100/health || exit 1

CMD ["erp-crm-server"]
