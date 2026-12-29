# Rust API and Compute Core

## Active ERP/CRM API and Database

The active ERP/CRM API is the Axum server in `services/erp-crm-core/crates/server/`. Its `/api/v1/*` routes are assembled in `src/main.rs`. `AppConfig` reads `TURSO_DATABASE_URL`, and `main()` currently passes it to `Database::open()`, which opens a local rusqlite database and initializes it through `init_schema()` in `src/db.rs`. A separate libSQL connector helper exists in `src/turso.rs` behind `db-libsql`, but the current `main()` startup does not call it.

The handbook generates a separate Rust schema catalog by running the `erp-schema-catalog` helper from this workspace. The helper calls the same `init_schema()` function against an in-memory SQLite database and exports table, column, foreign-key, and index metadata. It does not open the configured production database. The legacy Node.js schema catalog is a separate snapshot and is not the source for this Rust catalog.

```powershell
cargo test --manifest-path services/erp-crm-core/Cargo.toml -p erp_server
cargo run --manifest-path services/erp-crm-core/Cargo.toml -p erp_server --bin erp-schema-catalog
```

## Crate Boundary

The shared Rust compute crate lives at `packages/suite-core/`. Its manifest identifies the crate as `suite_core`, edition 2021, with `cdylib` and `rlib` outputs. Serde and Serde JSON are declared dependencies. JNI is conditional on non-WASM targets; `jni-export` and `wasm-export` are declared features.

These declarations establish build intent, not that every operation is currently called by every client. Verify a claimed integration by following the bridge/export and its call site before documenting it as active behavior.

The Node Product List press-asset route calls `SuiteCoreBridge.renderCatalogQrLabelPdf`, which invokes the `suite_render_catalog_qr_label_pdf` WebAssembly export. Rebuild `packages/suite-core` for `wasm32-unknown-unknown` and publish the matching frontend asset when changing this Rust renderer; verify the current bridge and asset paths before release. This renderer creates an A4 vector label sheet, while the Product List ZIP packages per-label SVGs and CSV metadata.

## Build and Test

```powershell
cargo test --manifest-path services/erp-crm-core/Cargo.toml -p erp_server
cargo test --manifest-path packages/suite-core/Cargo.toml
cargo check --manifest-path packages/suite-core/Cargo.toml
cargo tree --manifest-path packages/suite-core/Cargo.toml
cargo metadata --manifest-path packages/suite-core/Cargo.toml --locked --format-version 1
```

The server and compute crate have separate Cargo workspaces and lockfiles. For a specific target, install that target using rustup and follow the bridge's build configuration; do not assume a host `cargo test` proves a WASM or Android build.

## Local Invoice PDF Renderer

The Rust invoice renderer can write a PDF from an `InvoiceRenderData` JSON payload without involving the WASM bridge:

```powershell
cargo run --manifest-path packages/suite-core/Cargo.toml --example render_invoice_json -- input.json invoice-rust.pdf
```

This renders an A4 landscape invoice, splits invoices with more than 29 rows into 29-row landscape pages with the identical single-page layout structure, and appends an A4 portrait duplex page with payment and customer-ledger QR codes when `duplex_print` is true. Continuation sheets replace the authority signature with `continued on page no:x`, carry forward cumulative calculation summaries across pages, and place the authority signature with no page number on the final invoice sheet. Missing `duplex_print` defaults to true. The JSON may include `app_settings`, `customer_ledger_token`, `customer_id`, and `invoice_ledger_ref` to populate the QR content and bank details. Compare the output with the Python renderer for print/export modes and representative short and long invoices before considering a production switch.

The pure Rust PDF writer currently emits uncompressed page content streams, so its output can be larger than ReportLab's compressed PDFs, especially when vector QR modules are drawn as individual rectangles.

## Integration Surfaces

| Consumer | Evidence to inspect |
| --- | --- |
| Node.js | Native bridge/FFI source and the server call site |
| Browser | WASM build output, JS bridge, and frontend import/call site |
| Android | JNI exports, NDK configuration, Kotlin declaration, and caller |

Document payload schemas at the shared boundary first, then link the consumers. A Rust type or parity test alone does not prove that the production server currently invokes that code path.