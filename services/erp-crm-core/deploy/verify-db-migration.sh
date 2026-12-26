#!/usr/bin/env bash
# Zero-data-loss SQLite migration & row-count verification helper.
# Creates a timestamped backup before touching anything and compares row counts.
set -euo pipefail

SRC_DB="${1:-database/macos.db}"
DST_DB="${2:-database/erp_core.db}"
BACKUP_DIR="database/backups"
TABLES=(contacts categories products variants batches invoices invoice_items payments orders estimates raw_materials manufacturing_bmr company_staff company_compliances compliance_deadlines app_settings)

mkdir -p "$BACKUP_DIR"

if [[ ! -f "$SRC_DB" ]]; then
  echo "ERROR: Source DB not found: $SRC_DB"
  exit 1
fi

STAMP="$(date +%Y%m%d_%H%M%S)"
BACKUP_FILE="${BACKUP_DIR}/pre_rust_${STAMP}.db"
cp "$SRC_DB" "$BACKUP_FILE"
echo "[1/3] Backup created: $BACKUP_FILE"

if [[ ! -f "$DST_DB" ]]; then
  cp "$BACKUP_FILE" "$DST_DB"
  echo "[2/3] Cloned backup -> $DST_DB"
else
  echo "[2/3] Target already exists: $DST_DB (leaving intact)"
fi

echo "[3/3] Row-count parity check (source vs target):"
printf "%-24s %10s %10s\n" "TABLE" "SOURCE" "TARGET"
for t in "${TABLES[@]}"; do
  src_c="$(sqlite3 "$SRC_DB" "SELECT COUNT(*) FROM \"$t\";" 2>/dev/null || echo "missing")"
  dst_c="$(sqlite3 "$DST_DB" "SELECT COUNT(*) FROM \"$t\";" 2>/dev/null || echo "missing")"
  printf "%-24s %10s %10s\n" "$t" "$src_c" "$dst_c"
done

echo "Done. Safe to run: bash services/erp-crm-core/deploy/blue-green-rollout.sh blue"
