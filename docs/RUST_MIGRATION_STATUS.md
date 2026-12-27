# Rust Migration Status

## Active Services (Pure Rust at Runtime)

| Service | Folder | GHCR Image | Workflow |
| --- | --- | --- | --- |
| **ERP + CRM API** | `services/erp-crm-core/` | `ghcr.io/md-faizal/erp-crm-core` | `.github/workflows/deploy-erp-crm.yml` |
| **MacOS Shell (Frontend + Backend)** | `services/shell-workspace-core/` + `apps/web-desktop/` | `ghcr.io/md-faizal/macos-shell` | `.github/workflows/deploy-macos-shell.yml` |
| **Customer Portal Gateway** | `services/portal-gateway/` + `apps/customer-portal/` | `ghcr.io/md-faizal/customer-portal` | `.github/workflows/deploy-customer-portal.yml` |
| **Shared Compute Core (Library + WASM)** | `packages/suite-core/` | Linked into `erp-crm-core` + `erp_ffi.wasm` | Built by `deploy-erp-crm.yml` |

## Legacy Archive
- `archive/legacy-nodejs/` holds the retired Node.js backend (`services/api/`, `server-prod.js`, `deploy-backend.yml`, `deploy-rust-backends.yml`).

## Deferred / Not Needed Right Now
- **Zentra (`apps/zentra`)** cutover to `/api/v1/*` — **not needed right now**.
- **Android (`apps/android`)** cutover to `/api/v1/*` — **not needed right now**.

## Remaining Unported APIs (Currently in `archive/legacy-nodejs/services/api/`)
- **Billing & Sales:** PDF HTTP download endpoints (generators already exist in `packages/suite-core/src/documents/pdf/`), QR smart links (`/q/*`), public payment link pages & Razorpay order creation, plant fulfillment manifests, email reminder scheduler, estimates/orders update & delete.
- **Contacts (CRM):** public shipment tracking lookup, auto `ledger_token` generation, `activity-status` / `activity/update-all`.
- **Catalog (Products):** visual signatures / image search, catalog print assets, public product catalog.
- **Analytics:** `comparative-analysis`, `order-funnel`, `product-velocity`, worker-scoped dual stats.
- **Manufacturing & Directory:** GRN inward register, batch dispensing logs, technical staff endpoints, staff KYC & signature uploads, vault directory tree.
- **Other:** `cloud-storage` (uploads/downloads/thumbnails/shares), `departments/ai`, `departments/suggestions`, `/api/android/update`.
