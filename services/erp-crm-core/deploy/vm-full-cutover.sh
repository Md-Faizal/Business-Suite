#!/usr/bin/env bash
# Safe, self-contained VM setup & smoke-test script for both Rust backends.
# Run directly in your own SSH session on each VM (my-mac, cos, pro).
# Never prints or exports secret values.
set -euo pipefail

ERP_ENV="services/erp-crm-core/.env"
SRC_DB="${1:-database/macos.db}"
DST_DB="${2:-database/erp_core.db}"

echo "=== [1/5] Pre-flight env check (no secret values printed) ==="
if [[ ! -f "$ERP_ENV" ]]; then
  echo "ERROR: Missing $ERP_ENV. Copy services/erp-crm-core/.env.example and set required keys locally on this VM."
  exit 1
fi
set -a
# shellcheck disable=SC1090
source "$ERP_ENV"
set +a
if [[ -z "${ERP_JWT_SECRET:-}" ]]; then
  echo "ERROR: ERP_JWT_SECRET is empty in $ERP_ENV."
  exit 1
fi
echo "OK: required env file present."

echo "=== [2/5] Backup & DB parity check ==="
if [[ -f "$SRC_DB" ]]; then
  bash services/erp-crm-core/deploy/verify-db-migration.sh "$SRC_DB" "$DST_DB"
else
  echo "WARN: $SRC_DB not found — skipping clone (Rust will initialize $DST_DB)."
fi

echo "=== [3/5] Start erp-crm-blue (4101) & shell-workspace-blue (4201) ==="
bash services/erp-crm-core/deploy/blue-green-rollout.sh blue
docker compose -f services/shell-workspace-core/docker-compose.yml up -d --build shell-workspace-blue

echo "=== [4/5] Smoke tests on both live Rust containers ==="
curl -fsS http://127.0.0.1:4101/api/v1/health | grep -q '"status":"ok"'
curl -fsS http://127.0.0.1:4101/api/v1/meta | grep -q '"nexus-central-auth"'
curl -fsS http://127.0.0.1:4101/api/v1/openapi.json | grep -q '"openapi": "3.1.0"'
curl -fsS http://127.0.0.1:4101/api/v1/auth/nexus/status | grep -q '"nexus-central-auth"'
curl -fsS http://127.0.0.1:4201/api/v1/health | grep -q '"shell-workspace-core"'
echo "ALL SMOKE TESTS PASSED."

echo "=== [5/5] Next manual cutover & rollback commands ==="
cat <<'EOF'
To switch Nginx to Rust:
  sudo cp services/erp-crm-core/deploy/nginx-erp-crm.conf /etc/nginx/conf.d/rust-backends.conf
  sudo nginx -t && sudo systemctl reload nginx

Instant rollback to Node.js if needed:
  sudo rm -f /etc/nginx/conf.d/rust-backends.conf
  sudo nginx -t && sudo systemctl reload nginx

Only after multi-day soak test on all 3 VMs AND Zentra/Android cutover:
  git rm -r services/api && git commit -m "chore: retire legacy Node.js services/api"
EOF
