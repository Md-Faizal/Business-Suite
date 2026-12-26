# `erp-crm-core` — Headless Rust ERP + CRM Modular Monolith

Frontend-agnostic, offline-WASM-ready Rust backend replacing the business domains from `services/api/`.
MacOS shell chrome (`shell-macos`) and non-business workspace apps (`notes`, `calendar`, `cloud-storage`, `suggestions`) are strictly excluded.

## Crates
- `shared-kernel` — `wasm32`-clean primitives (`Money`, `TenantId`, `DomainError`, `DomainEvent`, `ApiEnvelope`)
- `crm` — Contacts models, validators, read-only `CrmReader` port
- `catalog` — Categories, products, validators (+ `suite_core::catalog` & `inventory`)
- `billing` — Invoices, payments, credit notes, validators (+ `suite_core::finance` & `sales`)
- `analytics` — Executive KPI DTOs (+ `suite_core::analytics`)
- `manufacturing` — Raw materials, BMR (+ `suite_core::manufacturing`)
- `directory` — Staff directory, licenses, deadlines
- `settings` — Business-only settings (rejects `dock_*`, `wallpaper_*`, `docker_*`)
- `documents` — PDF/DOCX/letterhead facade (`suite_core::documents`)
- `ffi` — Compiles all 9 pure domain crates into `erp_ffi.wasm` (offline, OS-independent)
- `server` — Single Axum binary (`/api/v1/*`, HS256 JWT auth, SSE `/api/v1/events`, OpenAPI 3.1 `/api/v1/openapi.json`)

## Commands
```bash
# Run all workspace tests
cargo test --workspace --manifest-path services/erp-crm-core/Cargo.toml

# Build production native server binary
cargo build --release --manifest-path services/erp-crm-core/Cargo.toml --bin erp-crm-server

# Build offline WASM core
cargo build --release --manifest-path services/erp-crm-core/crates/ffi/Cargo.toml --target wasm32-unknown-unknown
```

## Required Environment (Production)
- `NODE_ENV=production`
- `ERP_JWT_SECRET=<strong-random-secret>` *(server fails fast if missing)*
- `TURSO_DATABASE_URL=file:/app/database/erp_core.db` *(or `libsql://...` for Turso replica)*
- `TURSO_AUTH_TOKEN=<optional-for-remote-turso>`
