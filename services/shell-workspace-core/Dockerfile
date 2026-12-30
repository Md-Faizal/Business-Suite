# Minimal API-only runtime image — frontend static files are deployed separately to host Nginx.
FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates curl && rm -rf /var/lib/apt/lists/*
WORKDIR /app

COPY .ci-shell-server /usr/local/bin/macos-shell-server

ENV SHELL_HOST=0.0.0.0 \
    SHELL_PORT=4200 \
    SHELL_DATABASE_URL=file:/app/database/macos_shell.db

VOLUME ["/app/database"]
EXPOSE 4200

HEALTHCHECK --interval=10s --timeout=3s --retries=5 \
  CMD curl -fsS http://127.0.0.1:4200/health || exit 1

CMD ["macos-shell-server"]
