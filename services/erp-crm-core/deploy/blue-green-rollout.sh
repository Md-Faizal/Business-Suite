#!/usr/bin/env bash
# Zero-downtime, zero-data-loss blue/green rollout script for erp-crm-core.
# Run on a target VM ONLY after backing up /app/database and verifying ERP_JWT_SECRET.
set -euo pipefail

COMPOSE_FILE="services/erp-crm-core/docker-compose.yml"
DB_FILE="database/erp_core.db"
BACKUP_DIR="database/backups"
TARGET_SLOT="${1:-green}" # pass "blue" or "green"

if [[ "$TARGET_SLOT" == "blue" ]]; then
  PORT=4101
  SERVICE="erp-crm-blue"
elif [[ "$TARGET_SLOT" == "green" ]]; then
  PORT=4102
  SERVICE="erp-crm-green"
else
  echo "Usage: $0 [blue|green]"
  exit 1
fi

echo "[1/5] Verifying pre-deploy SQLite backup..."
mkdir -p "$BACKUP_DIR"
if [[ -f "$DB_FILE" ]]; then
  STAMP="$(date +%Y%m%d_%H%M%S)"
  cp "$DB_FILE" "$BACKUP_DIR/erp_core_${STAMP}.db"
  echo "Backup saved: $BACKUP_DIR/erp_core_${STAMP}.db"
fi

echo "[2/5] Building and starting inactive slot: $SERVICE (port $PORT)..."
docker compose -f "$COMPOSE_FILE" up -d --build "$SERVICE"

echo "[3/5] Waiting for healthcheck..."
for i in $(seq 1 30); do
  if curl -fsS "http://127.0.0.1:${PORT}/api/v1/health" >/dev/null; then
    echo "Healthcheck passed on port $PORT"
    break
  fi
  sleep 1
  if [[ "$i" -eq 30 ]]; then
    echo "ERROR: $SERVICE failed healthcheck — aborting without switching traffic!"
    exit 1
  fi
done

echo "[4/5] Verifying OpenAPI spec..."
curl -fsS "http://127.0.0.1:${PORT}/api/v1/openapi.json" | grep -q '"openapi": "3.1.0"'

echo "[5/5] Ready for atomic Nginx upstream switch to 127.0.0.1:${PORT} + 'sudo nginx -t && sudo systemctl reload nginx'."
echo "Rollback: keep previous slot running until soak test passes."
