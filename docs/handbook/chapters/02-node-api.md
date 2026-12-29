# Legacy Node.js Backend and API

## Scope and Status

This chapter describes the read-only Node.js source snapshot in `archive/legacy-nodejs/services/api/`. It is not the active Rust ERP/CRM API. Legacy Node code may still be deployed independently for recovery or compatibility, but repository archive status does not establish a current production process or host. For active `/api/v1/*` behavior, use [Rust API and Compute Core](#rust-core).

Do not treat root npm scripts or historical deployment notes as commands for the archived implementation without verifying their current targets. Do not modify the archived backend as part of Rust schema or API changes.

## Legacy Source Ownership

| Concern | Archived source |
| --- | --- |
| Express startup and route composition | `archive/legacy-nodejs/services/api/main/` |
| Domain departments and compatibility handlers | `archive/legacy-nodejs/services/api/departments/` |
| Database manager and migrations | `archive/legacy-nodejs/services/api/core/db/` |
| Legacy master schema | `archive/legacy-nodejs/services/api/core/db/schema-master.js` |
| Documentation-only schema snapshot | `tools/docs/legacy-nodejs-schema.js` |

The documentation snapshot is a separate copy used to render the legacy schema appendix. The active Rust catalog is generated from Rust's own `init_schema()` and must be consulted for Rust persistence.

## Reviewing a Legacy Contract

When investigating a legacy request, trace the archived route mount, middleware, department handler, database operation, and caller together. Confirm authentication and authorization behavior from the actual route chain; names and old handbook descriptions are not proof of current behavior.

Do not use the legacy Node schema catalog as evidence that the Rust database has the same tables, columns, indexes, or foreign-key actions. Compare the generated catalogs explicitly when checking a compatibility claim.
