#!/usr/bin/env bash
set -euo pipefail

# Sync Git-tracked Nginx configs (and optional utkal static site) to all 3 VMs together.
# Usage: bash infra/deploy/ubuntu/sync-nginx.sh [--with-static]

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../.." && pwd)"
VMS=("my-mac" "cos" "pro")
SITES=("mac.faizal.uk" "uca.faizal.uk" "utkal.faizal.uk")
WITH_STATIC=false

if [[ "${1:-}" == "--with-static" ]]; then
  WITH_STATIC=true
fi

for vm in "${VMS[@]}"; do
  echo "==> Syncing Nginx configs to ${vm}"
  for site in "${SITES[@]}"; do
    scp "${REPO_ROOT}/infra/deploy/nginx/${site}" "${vm}:/home/ubuntu/${site}.tmp"
    ssh "${vm}" "sudo mv /home/ubuntu/${site}.tmp /etc/nginx/sites-available/${site} && sudo ln -sf /etc/nginx/sites-available/${site} /etc/nginx/sites-enabled/${site}"
  done

  if [[ "${WITH_STATIC}" == "true" ]]; then
    echo "==> Syncing apps/uca-brand-site to ${vm}"
    scp -r "${REPO_ROOT}/apps/uca-brand-site" "${vm}:/home/ubuntu/uca-brand-site-tmp"
    ssh "${vm}" "sudo mkdir -p /home/ubuntu/MacOS-Production/apps/uca-brand-site && sudo rm -rf /home/ubuntu/MacOS-Production/apps/uca-brand-site/* && sudo cp -r /home/ubuntu/uca-brand-site-tmp/* /home/ubuntu/MacOS-Production/apps/uca-brand-site/ && rm -rf /home/ubuntu/uca-brand-site-tmp && sudo chmod -R a+rX /home/ubuntu/MacOS-Production/apps/uca-brand-site"
  fi

  ssh "${vm}" "sudo nginx -t && sudo systemctl reload nginx && echo '==> ${vm} OK'"
done
