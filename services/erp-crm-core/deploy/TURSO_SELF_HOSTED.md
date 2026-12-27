# Self-Hosted Turso (`sqld`) Multi-VM Setup

Runs **1 primary writer (`my-mac`)** and **embedded local replicas (`cos`, `pro`)** using `ghcr.io/tursodatabase/libsql-server:latest`.

## 1. On `my-mac` (Primary Writer)
Start `sqld` alongside the 3 Rust services (binds strictly to `127.0.0.1:8080` — expose only over your private VPN / Tailscale / SSH tunnel, never directly to the public internet):

```bash
cd /home/ubuntu/MacOS-Production
docker compose --profile turso-primary up -d sqld
curl -fsS http://127.0.0.1:8080/health
```

`my-mac` `.env`:
```env
TURSO_DATABASE_URL=http://127.0.0.1:8080
TURSO_AUTH_TOKEN=<optional-jwt-auth-key>
TURSO_LOCAL_REPLICA_PATH=
```

## 2. On `cos` and `pro` (Replicas)
Point each replica at `my-mac`'s **private** mesh/VPN address (do not run `--profile turso-primary` on `cos` or `pro`):

```env
TURSO_DATABASE_URL=http://<my-mac-private-ip>:8080
TURSO_AUTH_TOKEN=<same-auth-key>
TURSO_LOCAL_REPLICA_PATH=/app/database/erp_core_replica.db
TURSO_SYNC_INTERVAL_SECS=10
```

## 3. Backups
```bash
mkdir -p database/backups
cp database/sqld/erp_core.db database/backups/sqld_$(date +%Y%m%d_%H%M%S).db
```
