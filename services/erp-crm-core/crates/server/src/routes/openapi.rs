//! OpenAPI 3.1 contract endpoint (`GET /api/v1/openapi.json`) for web, Zentra, Android, and SDK codegen.

use axum::Json;
use serde_json::{json, Value};

pub async fn openapi_json() -> Json<Value> {
    Json(json!({
        "openapi": "3.1.0",
        "info": {
            "title": "ERP + CRM Headless Core API",
            "version": env!("CARGO_PKG_VERSION"),
            "description": "Frontend-agnostic Rust modular monolith API (Core 4: CRM, Catalog, Billing, Analytics + Medium: Manufacturing, Directory, Business Settings). Excludes MacOS shell and personal workspace apps."
        },
        "servers": [
            { "url": "/api/v1" }
        ],
        "components": {
            "securitySchemes": {
                "bearerAuth": {
                    "type": "http",
                    "scheme": "bearer",
                    "bearerFormat": "JWT"
                }
            }
        },
        "paths": {
            "/health": { "get": { "summary": "Service health check", "tags": ["system"] } },
            "/meta": { "get": { "summary": "Modules, API version, and excluded apps", "tags": ["system"] } },
            "/events": { "get": { "summary": "Server-Sent Events (SSE) domain event stream", "tags": ["system"] } },
            "/openapi.json": { "get": { "summary": "OpenAPI 3.1 specification", "tags": ["system"] } },
            "/auth/register": { "post": { "summary": "Register user account", "tags": ["auth"] } },
            "/auth/login": { "post": { "summary": "Authenticate and issue HS256 Bearer JWT", "tags": ["auth"] } },
            "/auth/me": { "get": { "summary": "Get authenticated principal claims", "tags": ["auth"], "security": [{ "bearerAuth": [] }] } },
            "/contacts": {
                "get": { "summary": "List contacts", "tags": ["crm"], "security": [{ "bearerAuth": [] }] },
                "post": { "summary": "Create contact", "tags": ["crm"], "security": [{ "bearerAuth": [] }] }
            },
            "/contacts/{id}": {
                "get": { "summary": "Get contact by ID", "tags": ["crm"], "security": [{ "bearerAuth": [] }] },
                "put": { "summary": "Update contact", "tags": ["crm"], "security": [{ "bearerAuth": [] }] },
                "delete": { "summary": "Delete contact", "tags": ["crm"], "security": [{ "bearerAuth": [] }] }
            },
            "/contacts/{id}/ledger": {
                "get": { "summary": "Customer ledger summary (opening + invoices - payments - credit notes)", "tags": ["billing"], "security": [{ "bearerAuth": [] }] }
            },
            "/categories": {
                "get": { "summary": "List product categories", "tags": ["catalog"], "security": [{ "bearerAuth": [] }] },
                "post": { "summary": "Create product category", "tags": ["catalog"], "security": [{ "bearerAuth": [] }] }
            },
            "/categories/{id}": {
                "get": { "summary": "Get product category", "tags": ["catalog"], "security": [{ "bearerAuth": [] }] },
                "put": { "summary": "Update product category", "tags": ["catalog"], "security": [{ "bearerAuth": [] }] },
                "delete": { "summary": "Delete unused product category", "tags": ["catalog"], "security": [{ "bearerAuth": [] }] }
            },
            "/products": {
                "get": { "summary": "List products", "tags": ["catalog"], "security": [{ "bearerAuth": [] }] },
                "post": { "summary": "Create product", "tags": ["catalog"], "security": [{ "bearerAuth": [] }] }
            },
            "/products/{id}": {
                "get": { "summary": "Get product by ID", "tags": ["catalog"], "security": [{ "bearerAuth": [] }] },
                "put": { "summary": "Update product", "tags": ["catalog"], "security": [{ "bearerAuth": [] }] },
                "delete": { "summary": "Delete product", "tags": ["catalog"], "security": [{ "bearerAuth": [] }] }
            },
            "/products/{product_id}/variants": {
                "get": { "summary": "List product variants", "tags": ["catalog"], "security": [{ "bearerAuth": [] }] },
                "post": { "summary": "Create product variant", "tags": ["catalog"], "security": [{ "bearerAuth": [] }] }
            },
            "/variants/{variant_id}/batches": {
                "get": { "summary": "List variant batches", "tags": ["catalog"], "security": [{ "bearerAuth": [] }] },
                "post": { "summary": "Create variant batch", "tags": ["catalog"], "security": [{ "bearerAuth": [] }] }
            },
            "/invoices/{invoice_id}/items": {
                "get": { "summary": "List invoice line items", "tags": ["billing"], "security": [{ "bearerAuth": [] }] },
                "post": { "summary": "Add invoice line item", "tags": ["billing"], "security": [{ "bearerAuth": [] }] }
            },
            "/orders": {
                "get": { "summary": "List sales orders", "tags": ["billing"], "security": [{ "bearerAuth": [] }] },
                "post": { "summary": "Create sales order", "tags": ["billing"], "security": [{ "bearerAuth": [] }] }
            },
            "/estimates": {
                "get": { "summary": "List estimates / quotes", "tags": ["billing"], "security": [{ "bearerAuth": [] }] },
                "post": { "summary": "Create estimate / quote", "tags": ["billing"], "security": [{ "bearerAuth": [] }] }
            },
            "/manufacturing/bmr": {
                "get": { "summary": "List batch manufacturing records (BMR)", "tags": ["manufacturing"], "security": [{ "bearerAuth": [] }] },
                "post": { "summary": "Create BMR record", "tags": ["manufacturing"], "security": [{ "bearerAuth": [] }] }
            },
            "/directory/licenses": {
                "get": { "summary": "List company compliance licenses", "tags": ["directory"], "security": [{ "bearerAuth": [] }] },
                "post": { "summary": "Create compliance license", "tags": ["directory"], "security": [{ "bearerAuth": [] }] }
            },
            "/directory/deadlines": {
                "get": { "summary": "List compliance deadlines", "tags": ["directory"], "security": [{ "bearerAuth": [] }] },
                "post": { "summary": "Create compliance deadline", "tags": ["directory"], "security": [{ "bearerAuth": [] }] }
            },
            "/invoices": {
                "get": { "summary": "List invoices", "tags": ["billing"], "security": [{ "bearerAuth": [] }] },
                "post": { "summary": "Create invoice", "tags": ["billing"], "security": [{ "bearerAuth": [] }] }
            },
            "/invoices/{id}": {
                "get": { "summary": "Get invoice by ID", "tags": ["billing"], "security": [{ "bearerAuth": [] }] },
                "delete": { "summary": "Delete invoice", "tags": ["billing"], "security": [{ "bearerAuth": [] }] }
            },
            "/payments": {
                "get": { "summary": "List payments & credit notes", "tags": ["billing"], "security": [{ "bearerAuth": [] }] },
                "post": { "summary": "Record payment or credit note", "tags": ["billing"], "security": [{ "bearerAuth": [] }] }
            },
            "/analytics/summary": {
                "get": { "summary": "Cross-domain executive KPI summary", "tags": ["analytics"], "security": [{ "bearerAuth": [] }] }
            },
            "/manufacturing/raw-materials": {
                "get": { "summary": "List raw materials", "tags": ["manufacturing"], "security": [{ "bearerAuth": [] }] },
                "post": { "summary": "Create raw material", "tags": ["manufacturing"], "security": [{ "bearerAuth": [] }] }
            },
            "/directory/staff": {
                "get": { "summary": "List company staff directory", "tags": ["directory"], "security": [{ "bearerAuth": [] }] },
                "post": { "summary": "Add staff member", "tags": ["directory"], "security": [{ "bearerAuth": [] }] }
            },
            "/settings": {
                "get": { "summary": "List business/tenant settings", "tags": ["settings"], "security": [{ "bearerAuth": [] }] },
                "put": { "summary": "Upsert business setting (rejects shell/Docker keys)", "tags": ["settings"], "security": [{ "bearerAuth": [] }] }
            }
        }
    }))
}
