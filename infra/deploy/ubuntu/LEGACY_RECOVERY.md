# Temporary Legacy MacOS Recovery

The legacy recovery stack is isolated from the Rust stack:

- Legacy Node API/static shell: `127.0.0.1:3011`
- Temporary public host: `https://mac2.faizal.uk`
- Active Rust host: unchanged at `https://mac.faizal.uk`
- One-way database source: `/home/ubuntu/MacOS-Production/database/MacOS.db`
- Turso/sqld target: `/home/ubuntu/stack/apps/macos-rust/database/sqld/erp_core.db`

## Deploy on my-mac

```bash
cd /home/ubuntu/stack/apps/macos-rust
git pull origin main

docker compose -f infra/deploy/ubuntu/docker-compose.legacy.yml up -d --build legacy-macos
curl -fsS http://127.0.0.1:3011/health

sudo certbot --nginx -d mac2.faizal.uk --redirect
sudo cp infra/deploy/ubuntu/mac2-nginx.conf /etc/nginx/conf.d/mac2.conf
sudo nginx -t
sudo systemctl reload nginx
```

The source SQLite database is mounted directly. Use a database snapshot before making live legacy writes when possible.

## Snapshot legacy SQLite into sqld

Run manually:

```bash
sudo bash infra/deploy/ubuntu/legacy-snapshot-sync.sh
```

Automatic every five minutes:

```bash
(sudo crontab -l 2>/dev/null | grep -v 'legacy-snapshot-sync.sh'; \
  echo '*/5 * * * * cd /home/ubuntu/stack/apps/macos-rust && sudo bash infra/deploy/ubuntu/legacy-snapshot-sync.sh >> /var/log/legacy-snapshot-sync.log 2>&1') | sudo crontab -
```

The sync performs a consistent SQLite backup, verifies `PRAGMA integrity_check`, briefly stops the `sqld` and Rust ERP containers, replaces the sqld database file, restarts `sqld`, and restarts ERP. This is one-way: legacy SQLite is authoritative while this recovery mode is enabled.
