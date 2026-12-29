# SQLite Persistence and Migrations

## Separate Schema Owners

The active Rust ERP/CRM API and the archived Node.js backend have separate schema definitions. Their catalogs must not be treated as interchangeable:

| Runtime | Schema source | Catalog |
| --- | --- | --- |
| Rust ERP/CRM API | `services/erp-crm-core/crates/server/src/db.rs`, `init_schema()` | Generated directly from the Rust initializer in an in-memory SQLite database |
| Archived Node.js implementation | `archive/legacy-nodejs/services/api/core/db/schema-master.js` | Generated from the documentation-owned snapshot at `tools/docs/legacy-nodejs-schema.js` |

The Node.js schema snapshot is preserved for legacy reference and is not loaded by the Rust server. Similar table or column names do not prove the schemas are identical. Use the corresponding appendix in the handbook when checking a runtime's declared schema.

## Rust Database Startup

`services/erp-crm-core/crates/server/src/db.rs` opens the configured SQLite database, enables WAL and foreign keys, and calls `init_schema()`. That initializer creates the Rust baseline tables, migrates older order columns to `order_number` and `order_notes`, and normalizes supported ledger statuses. `Database::open()` then reconciles ledger state.

The URL is read from `TURSO_DATABASE_URL`, but the current server startup passes it to `Database::open()`, which opens a local rusqlite path after removing an optional `file:` prefix. The separate libSQL connector helper is not wired into `main()` startup. Confirm the effective environment and deployment mounts before describing a production file path; the code default is `file:./database/erp_core.db`.

The handbook's Rust schema exporter calls the same `init_schema()` against an in-memory connection and reads SQLite metadata. It never opens the configured database or includes production rows. Its output documents the baseline after Rust initialization, not the result of every possible later production migration.

## Legacy Node.js Database

The legacy Node.js `DatabaseManager` and schema remain under `archive/legacy-nodejs/`. Its historical database path and startup-repair behavior do not describe the active Rust API. The Node schema catalog uses a documentation-owned copy so handbook generation does not depend on importing archived backend code.

Treat legacy Node migration scripts and database paths as specific to that implementation. Do not run them against the Rust database. The old manager's repair and cleanup behavior may alter a database at startup; review its archived code and test only on disposable copies if legacy recovery work is explicitly required.

## Migration Safety Workflow

For a Rust schema alteration:

1. Search Rust readers and writers for the target table and column; include each client using the API.
2. Decide whether the migration is additive, backfilling, constraint-changing, or destructive. State how older server versions behave during rollout.
3. Update the Rust initializer or migration path and add focused tests for empty and representative legacy databases.
4. Run the same initialization/migration twice and assert the resulting schema and preserved values.
5. Verify backup creation and a restore path before any destructive operation. Never test recovery against the only copy of a database.
6. Rebuild the generated Rust schema catalog and update the handbook when the declared schema changes.

For changes to the archived Node.js schema, keep that work separate from Rust migrations and use a disposable copy. Do not infer cross-runtime parity from either catalog alone; compare the relevant tables and columns explicitly.

## Backup and Runtime Files

SQLite WAL mode means a live database may also have WAL-related sidecar files. Use a tested SQLite-aware backup procedure, not an uncoordinated copy of a changing database file. Production backup frequency, off-host retention, restore tests, RPO/RTO, and accountable operator are owner-confirmation items.

Never include database files, production backups, user uploads, or real records in handbook artifacts. Generated schema catalogs contain structure only. Respect `.gitignore` and active Docker volume mounts when changing persistence paths.

## Schema Reference Maintenance

`docs/DATABASE_SCHEMA.md` and `docs/BILLING_DB_SCHEMA.md` are explanatory references; verify which runtime they describe before applying them. The generated handbook includes distinct legacy Node.js and Rust catalogs. Record relationships and delete actions exactly, distinguish a normal index from a unique index, and link the route/service that writes the data. If a table has no clear owner or migration path, record that as a gap rather than guessing.
