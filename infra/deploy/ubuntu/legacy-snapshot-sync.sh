#!/bin/bash
set -euo pipefail

SOURCE_DB="${LEGACY_MACOS_DB:-/home/ubuntu/MacOS-Production/database/MacOS.db}"
STACK_DIR="${MACOS_STACK_DIR:-/home/ubuntu/stack/apps/macos-rust}"
TARGET_DIR="${STACK_DIR}/database/sqld"
TARGET_DB="${TARGET_DIR}/erp_core.db"
COMPOSE_FILE="${STACK_DIR}/docker-compose.yml"

if [ ! -f "$SOURCE_DB" ]; then
    echo "Legacy SQLite source not found: $SOURCE_DB" >&2
    exit 1
fi

mkdir -p "$TARGET_DIR" "$(dirname "$TARGET_DB")"
BACKUP_DIR="${STACK_DIR}/database/backups"
mkdir -p "$BACKUP_DIR"
STAMP="$(date +%Y%m%d_%H%M%S)"
SNAPSHOT="${BACKUP_DIR}/legacy-macos-${STAMP}.db"

python3 - "$SOURCE_DB" "$SNAPSHOT" <<'PY'
import sqlite3
import sys

source = sys.argv[1]
target = sys.argv[2]

src = sqlite3.connect(f"file:{source}?mode=ro", uri=True)
dst = sqlite3.connect(target)
src.backup(dst)
result = dst.execute("PRAGMA integrity_check").fetchone()
if not result or result[0] != "ok":
    raise SystemExit("Snapshot integrity check failed")
dst.close()
src.close()
PY

cd "$STACK_DIR"
docker compose stop sqld erp-crm-blue erp-crm-green >/dev/null 2>&1 || true
cp -f "$SNAPSHOT" "$TARGET_DB"
rm -f "${TARGET_DB}-shm" "${TARGET_DB}-wal"
docker compose --profile turso-primary up -d sqld

docker compose up -d erp-crm-blue erp-crm-green >/dev/null 2>&1 || true

echo "Legacy SQLite snapshot synchronized: $SOURCE_DB -> $TARGET_DB"
