//! Extended ERP+CRM sub-resource endpoints:
//! - `GET/POST /api/v1/products/:product_id/variants`
//! - `GET/POST /api/v1/variants/:variant_id/batches`
//! - `GET/POST /api/v1/invoices/:invoice_id/items`
//! - `GET/POST /api/v1/orders`
//! - `GET/POST /api/v1/estimates`
//! - `GET/POST /api/v1/manufacturing/bmr`
//! - `GET/POST /api/v1/directory/licenses`
//! - `GET/POST /api/v1/directory/deadlines`

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use erp_shared_kernel::{ApiEnvelope, DomainError};
use serde::Deserialize;
use serde_json::json;

use crate::AppState;

#[derive(Deserialize)]
pub struct VariantInput {
    pub pack_size_value: String,
    pub pack_size_type: String,
}

#[derive(Deserialize)]
pub struct BatchInput {
    pub batch_no: String,
    pub mrp: f64,
    pub mfg_date: Option<String>,
    pub exp_date: Option<String>,
}

#[derive(Deserialize, Default)]
pub struct VariantUpdateInput {
    pub pack_size_value: Option<String>,
    pub pack_size_type: Option<String>,
}

#[derive(Deserialize, Default)]
pub struct BatchUpdateInput {
    pub batch_no: Option<String>,
    pub mrp: Option<f64>,
    pub mfg_date: Option<String>,
    pub exp_date: Option<String>,
    pub units_sold: Option<i64>,
}

#[derive(Deserialize)]
pub struct InvoiceItemInput {
    pub product_id: Option<i64>,
    pub variant_id: Option<i64>,
    pub batch_id: Option<i64>,
    pub qty: i64,
    pub rate: f64,
    #[serde(default)]
    pub gst_percent: f64,
    pub final_amount: Option<f64>,
}

#[derive(Deserialize)]
pub struct OrderInput {
    pub customer_id: i64,
    #[serde(alias = "order_no")]
    pub order_number: String,
    pub status: Option<String>,
    #[serde(default)]
    pub total_amount: f64,
    #[serde(alias = "notes")]
    pub order_notes: Option<String>,
}

#[derive(Deserialize)]
pub struct EstimateInput {
    pub customer_id: i64,
    pub estimate_no: String,
    #[serde(default)]
    pub grand_total: f64,
    pub notes: Option<String>,
}

#[derive(Deserialize)]
pub struct BmrInput {
    pub batch_no: String,
    pub product_id: Option<i64>,
    pub product_name: String,
    #[serde(default)]
    pub target_qty: f64,
    pub status: Option<String>,
}

#[derive(Deserialize)]
pub struct LicenseInput {
    pub license_name: String,
    pub license_no: String,
    pub authority: Option<String>,
    pub expiry_date: Option<String>,
    pub status: Option<String>,
}

#[derive(Deserialize)]
pub struct DeadlineInput {
    pub title: String,
    pub due_date: String,
    pub status: Option<String>,
    pub notes: Option<String>,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/products/:product_id/variants",
            get(list_variants).post(create_variant),
        )
        .route(
            "/products/variants/:variant_id",
            axum::routing::put(update_variant).delete(delete_variant),
        )
        .route(
            "/variants/:variant_id/batches",
            get(list_batches).post(create_batch),
        )
        .route(
            "/products/batches/:batch_id",
            axum::routing::put(update_batch).delete(delete_batch),
        )
        .route(
            "/invoices/:invoice_id/items",
            get(list_invoice_items).post(create_invoice_item),
        )
        .route("/orders", get(list_orders).post(create_order))
        .route("/orders/next-number", get(next_order_number))
        .route(
            "/orders/resolve-invoice-qr",
            axum::routing::post(resolve_invoice_qr),
        )
        .route(
            "/orders/rolling-list",
            get(order_rolling_list).post(add_rolling_list_item),
        )
        .route("/orders/rolling-list/counts", get(order_rolling_counts))
        .route(
            "/orders/rolling-list/:item_id/notes",
            axum::routing::post(add_rolling_list_note),
        )
        .route(
            "/orders/rolling-list/:item_id",
            get(list_customer_rolling_list)
                .patch(update_rolling_list_item)
                .delete(delete_rolling_list_item),
        )
        .route(
            "/orders/manifest",
            axum::routing::post(create_or_append_manifest),
        )
        .route("/orders/manifests", get(list_order_manifests))
        .route(
            "/orders/manifests/:id",
            get(get_order_manifest)
                .put(update_order_manifest)
                .delete(delete_order_manifest),
        )
        .route(
            "/orders/:id",
            get(get_order).put(update_order).delete(delete_order),
        )
        .route("/estimates", get(list_estimates).post(create_estimate))
        .route("/manufacturing/bmr", get(list_bmr).post(create_bmr))
        .route(
            "/directory/licenses",
            get(list_licenses).post(create_license),
        )
        .route(
            "/directory/deadlines",
            get(list_deadlines).post(create_deadline),
        )
}

fn bad_req(msg: &str) -> Response {
    (
        StatusCode::BAD_REQUEST,
        Json(json!({ "ok": false, "error": DomainError::validation(msg) })),
    )
        .into_response()
}

fn db_err(err: DomainError) -> Response {
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        Json(json!({ "ok": false, "error": err })),
    )
        .into_response()
}

async fn list_variants(State(s): State<AppState>, Path(product_id): Path<i64>) -> Response {
    match s.db.list_variants(product_id) {
        Ok(v) => (StatusCode::OK, Json(ApiEnvelope::ok(v))).into_response(),
        Err(e) => db_err(e),
    }
}

async fn create_variant(
    State(s): State<AppState>,
    Path(product_id): Path<i64>,
    Json(input): Json<VariantInput>,
) -> Response {
    if input.pack_size_value.trim().is_empty() || input.pack_size_type.trim().is_empty() {
        return bad_req("pack_size_value and pack_size_type are required");
    }
    match s
        .db
        .create_variant(product_id, &input.pack_size_value, &input.pack_size_type)
    {
        Ok(v) => (StatusCode::CREATED, Json(ApiEnvelope::ok(v))).into_response(),
        Err(e) => db_err(e),
    }
}

async fn update_variant(
    State(s): State<AppState>,
    Path(variant_id): Path<i64>,
    Json(input): Json<VariantUpdateInput>,
) -> Response {
    match s.db.update_variant(
        variant_id,
        input.pack_size_value.as_deref(),
        input.pack_size_type.as_deref(),
    ) {
        Ok(Some(value)) => (StatusCode::OK, Json(ApiEnvelope::ok(value))).into_response(),
        Ok(None) => (
            StatusCode::NOT_FOUND,
            Json(json!({ "ok": false, "error": DomainError::not_found("Variant") })),
        )
            .into_response(),
        Err(e) => {
            if e.code == "VALIDATION_ERROR" {
                (
                    StatusCode::BAD_REQUEST,
                    Json(json!({ "ok": false, "error": e })),
                )
                    .into_response()
            } else {
                db_err(e)
            }
        }
    }
}

async fn delete_variant(State(s): State<AppState>, Path(variant_id): Path<i64>) -> Response {
    match s.db.delete_variant(variant_id) {
        Ok(true) => (
            StatusCode::OK,
            Json(json!({ "ok": true, "deleted_id": variant_id })),
        )
            .into_response(),
        Ok(false) => (
            StatusCode::NOT_FOUND,
            Json(json!({ "ok": false, "error": DomainError::not_found("Variant") })),
        )
            .into_response(),
        Err(e) => db_err(e),
    }
}

async fn list_batches(State(s): State<AppState>, Path(variant_id): Path<i64>) -> Response {
    match s.db.list_batches(variant_id) {
        Ok(v) => (StatusCode::OK, Json(ApiEnvelope::ok(v))).into_response(),
        Err(e) => db_err(e),
    }
}

async fn create_batch(
    State(s): State<AppState>,
    Path(variant_id): Path<i64>,
    Json(input): Json<BatchInput>,
) -> Response {
    if input.batch_no.trim().is_empty() || input.mrp < 0.0 {
        return bad_req("batch_no is required and mrp must be non-negative");
    }
    match s.db.create_batch(
        variant_id,
        &input.batch_no,
        input.mrp,
        input.mfg_date.as_deref(),
        input.exp_date.as_deref(),
    ) {
        Ok(v) => (StatusCode::CREATED, Json(ApiEnvelope::ok(v))).into_response(),
        Err(e) => db_err(e),
    }
}

async fn update_batch(
    State(s): State<AppState>,
    Path(batch_id): Path<i64>,
    Json(input): Json<BatchUpdateInput>,
) -> Response {
    match s.db.update_batch(
        batch_id,
        input.batch_no.as_deref(),
        input.mrp,
        input.mfg_date.as_deref().map(Some),
        input.exp_date.as_deref().map(Some),
        input.units_sold,
    ) {
        Ok(Some(value)) => (StatusCode::OK, Json(ApiEnvelope::ok(value))).into_response(),
        Ok(None) => (
            StatusCode::NOT_FOUND,
            Json(json!({ "ok": false, "error": DomainError::not_found("Batch") })),
        )
            .into_response(),
        Err(e) => {
            if e.code == "VALIDATION_ERROR" {
                (
                    StatusCode::BAD_REQUEST,
                    Json(json!({ "ok": false, "error": e })),
                )
                    .into_response()
            } else {
                db_err(e)
            }
        }
    }
}

async fn delete_batch(State(s): State<AppState>, Path(batch_id): Path<i64>) -> Response {
    match s.db.delete_batch(batch_id) {
        Ok(true) => (
            StatusCode::OK,
            Json(json!({ "ok": true, "deleted_id": batch_id })),
        )
            .into_response(),
        Ok(false) => (
            StatusCode::NOT_FOUND,
            Json(json!({ "ok": false, "error": DomainError::not_found("Batch") })),
        )
            .into_response(),
        Err(e) => db_err(e),
    }
}

async fn list_invoice_items(State(s): State<AppState>, Path(invoice_id): Path<i64>) -> Response {
    match s.db.list_invoice_items(invoice_id) {
        Ok(v) => (StatusCode::OK, Json(ApiEnvelope::ok(v))).into_response(),
        Err(e) => db_err(e),
    }
}

async fn create_invoice_item(
    State(s): State<AppState>,
    Path(invoice_id): Path<i64>,
    Json(input): Json<InvoiceItemInput>,
) -> Response {
    if input.qty <= 0 || input.rate < 0.0 {
        return bad_req("qty must be positive and rate cannot be negative");
    }
    let final_amt = input
        .final_amount
        .unwrap_or_else(|| input.qty as f64 * input.rate * (1.0 + input.gst_percent / 100.0));
    match s.db.create_invoice_item(
        invoice_id,
        input.product_id,
        input.variant_id,
        input.batch_id,
        input.qty,
        input.rate,
        input.gst_percent,
        final_amt,
    ) {
        Ok(v) => (StatusCode::CREATED, Json(ApiEnvelope::ok(v))).into_response(),
        Err(e) => db_err(e),
    }
}

async fn next_order_number(State(s): State<AppState>) -> Response {
    let next = s.db.list_orders().map(|o| o.len() + 1).unwrap_or(1);
    let order_number = format!("ORD-{next:04}");
    (
        StatusCode::OK,
        Json(ApiEnvelope::ok(json!({ "order_number": order_number }))),
    )
        .into_response()
}

async fn order_rolling_list(State(s): State<AppState>) -> Response {
    let total = s.db.list_orders().map(|o| o.len()).unwrap_or(0);
    (
        StatusCode::OK,
        Json(ApiEnvelope::ok(json!({
            "items": [],
            "counts": { "total": total, "all": total, "pending": total, "completed": 0, "cancelled": 0 }
        }))),
    )
        .into_response()
}

async fn list_order_manifests(State(s): State<AppState>) -> Response {
    let Ok(conn) = s.db.lock() else {
        return db_err(DomainError::validation("Database lock error"));
    };
    let mut rows_out: Vec<serde_json::Value> = Vec::new();
    if let Ok(mut stmt) = conn.prepare(
        "SELECT id, share_token, title, COALESCE(status, 'active'), order_ids_json, submission_json, created_at
         FROM order_manifests
         ORDER BY id DESC",
    ) {
        if let Ok(rows) = stmt.query_map([], |r| {
            let order_ids_raw: Option<String> = r.get(4)?;
            let sub_raw: Option<String> = r.get(5)?;
            Ok(json!({
                "id": r.get::<_, i64>(0)?,
                "share_token": r.get::<_, String>(1)?,
                "title": r.get::<_, Option<String>>(2)?,
                "status": r.get::<_, String>(3)?,
                "order_ids": order_ids_raw.as_deref().and_then(|j| serde_json::from_str::<serde_json::Value>(j).ok()).unwrap_or_else(|| json!([])),
                "submission": sub_raw.as_deref().and_then(|j| serde_json::from_str::<serde_json::Value>(j).ok()).unwrap_or(serde_json::Value::Null),
                "created_at": r.get::<_, Option<String>>(6)?,
            }))
        }) {
            rows_out = rows.flatten().collect();
        }
    }
    (StatusCode::OK, Json(ApiEnvelope::ok(rows_out))).into_response()
}

async fn order_rolling_counts(State(s): State<AppState>) -> Response {
    match s.db.list_orders() {
        Ok(orders) => {
            let total = orders.len();
            (
                StatusCode::OK,
                Json(ApiEnvelope::ok(json!({
                    "total": total,
                    "all": total,
                    "pending": total,
                    "completed": 0,
                    "cancelled": 0
                }))),
            )
                .into_response()
        }
        Err(e) => db_err(e),
    }
}

async fn list_orders(State(s): State<AppState>) -> Response {
    match s.db.list_orders() {
        Ok(v) => (StatusCode::OK, Json(ApiEnvelope::ok(v))).into_response(),
        Err(e) => db_err(e),
    }
}

async fn create_order(State(s): State<AppState>, Json(input): Json<OrderInput>) -> Response {
    if input.customer_id <= 0 || input.order_number.trim().is_empty() {
        return bad_req("Valid customer_id and order_number are required");
    }
    match s.db.create_order(
        input.customer_id,
        &input.order_number,
        input.status.as_deref().unwrap_or("PENDING"),
        input.total_amount,
        input.order_notes.as_deref(),
    ) {
        Ok(v) => (StatusCode::CREATED, Json(ApiEnvelope::ok(v))).into_response(),
        Err(e) => db_err(e),
    }
}

async fn list_estimates(State(s): State<AppState>) -> Response {
    match s.db.list_estimates() {
        Ok(v) => (StatusCode::OK, Json(ApiEnvelope::ok(v))).into_response(),
        Err(e) => db_err(e),
    }
}

async fn create_estimate(State(s): State<AppState>, Json(input): Json<EstimateInput>) -> Response {
    if input.customer_id <= 0 || input.estimate_no.trim().is_empty() {
        return bad_req("Valid customer_id and estimate_no are required");
    }
    match s.db.create_estimate(
        input.customer_id,
        &input.estimate_no,
        input.grand_total,
        input.notes.as_deref(),
    ) {
        Ok(v) => (StatusCode::CREATED, Json(ApiEnvelope::ok(v))).into_response(),
        Err(e) => db_err(e),
    }
}

async fn list_bmr(State(s): State<AppState>) -> Response {
    match s.db.list_bmr() {
        Ok(v) => (StatusCode::OK, Json(ApiEnvelope::ok(v))).into_response(),
        Err(e) => db_err(e),
    }
}

async fn create_bmr(State(s): State<AppState>, Json(input): Json<BmrInput>) -> Response {
    if input.batch_no.trim().is_empty() || input.product_name.trim().is_empty() {
        return bad_req("batch_no and product_name are required");
    }
    match s.db.create_bmr(
        &input.batch_no,
        input.product_id,
        &input.product_name,
        input.target_qty,
        input.status.as_deref().unwrap_or("PLANNED"),
    ) {
        Ok(v) => (StatusCode::CREATED, Json(ApiEnvelope::ok(v))).into_response(),
        Err(e) => db_err(e),
    }
}

async fn list_licenses(State(s): State<AppState>) -> Response {
    match s.db.list_licenses() {
        Ok(v) => (StatusCode::OK, Json(ApiEnvelope::ok(v))).into_response(),
        Err(e) => db_err(e),
    }
}

async fn create_license(State(s): State<AppState>, Json(input): Json<LicenseInput>) -> Response {
    if input.license_name.trim().is_empty() || input.license_no.trim().is_empty() {
        return bad_req("license_name and license_no are required");
    }
    match s.db.create_license(
        &input.license_name,
        &input.license_no,
        input.authority.as_deref(),
        input.expiry_date.as_deref(),
        input.status.as_deref().unwrap_or("ACTIVE"),
    ) {
        Ok(v) => (StatusCode::CREATED, Json(ApiEnvelope::ok(v))).into_response(),
        Err(e) => db_err(e),
    }
}

async fn list_deadlines(State(s): State<AppState>) -> Response {
    match s.db.list_deadlines() {
        Ok(v) => (StatusCode::OK, Json(ApiEnvelope::ok(v))).into_response(),
        Err(e) => db_err(e),
    }
}

async fn create_deadline(State(s): State<AppState>, Json(input): Json<DeadlineInput>) -> Response {
    if input.title.trim().is_empty() || input.due_date.trim().is_empty() {
        return bad_req("title and due_date are required");
    }
    match s.db.create_deadline(
        &input.title,
        &input.due_date,
        input.status.as_deref().unwrap_or("PENDING"),
        input.notes.as_deref(),
    ) {
        Ok(v) => (StatusCode::CREATED, Json(ApiEnvelope::ok(v))).into_response(),
        Err(e) => db_err(e),
    }
}

async fn get_order(State(s): State<AppState>, Path(id): Path<i64>) -> Response {
    match s.db.list_orders() {
        Ok(list) => match list
            .into_iter()
            .find(|o| o.get("id").and_then(|v| v.as_i64()) == Some(id))
        {
            Some(order) => (StatusCode::OK, Json(ApiEnvelope::ok(order))).into_response(),
            None => (
                StatusCode::NOT_FOUND,
                Json(json!({ "ok": false, "error": DomainError::not_found("Order") })),
            )
                .into_response(),
        },
        Err(e) => db_err(e),
    }
}

async fn update_order(
    State(s): State<AppState>,
    Path(id): Path<i64>,
    Json(payload): Json<serde_json::Value>,
) -> Response {
    let found = {
        let Ok(conn) = s.db.lock() else {
            return db_err(DomainError::validation("Database lock error"));
        };
        let exists: i64 = conn
            .query_row(
                "SELECT COUNT(1) FROM orders WHERE id = ?1",
                rusqlite::params![id],
                |r| r.get(0),
            )
            .unwrap_or(0);
        if exists == 0 {
            false
        } else {
            if let Some(status) = payload.get("status").and_then(|v| v.as_str()) {
                let _ = conn.execute(
                    "UPDATE orders SET status = ?1 WHERE id = ?2",
                    rusqlite::params![status, id],
                );
            }
            if let Some(total) = payload
                .get("total_amount")
                .and_then(|v| v.as_f64().or_else(|| v.as_str().and_then(|st| st.parse::<f64>().ok())))
            {
                let _ = conn.execute(
                    "UPDATE orders SET total_amount = ?1 WHERE id = ?2",
                    rusqlite::params![total, id],
                );
            }
            if let Some(notes) = payload
                .get("order_notes")
                .or_else(|| payload.get("notes"))
                .and_then(|v| v.as_str())
            {
                let _ = conn.execute(
                    "UPDATE orders SET order_notes = ?1 WHERE id = ?2",
                    rusqlite::params![notes, id],
                );
            }
            true
        }
    };
    if !found {
        return (
            StatusCode::NOT_FOUND,
            Json(json!({ "ok": false, "error": DomainError::not_found("Order") })),
        )
            .into_response();
    }
    get_order(State(s), Path(id)).await
}

async fn delete_order(State(s): State<AppState>, Path(id): Path<i64>) -> Response {
    let Ok(conn) = s.db.lock() else {
        return db_err(DomainError::validation("Database lock error"));
    };
    let deleted = conn
        .execute("DELETE FROM orders WHERE id = ?1", rusqlite::params![id])
        .unwrap_or(0);
    if deleted == 0 {
        return (
            StatusCode::NOT_FOUND,
            Json(json!({ "ok": false, "error": DomainError::not_found("Order") })),
        )
            .into_response();
    }
    (StatusCode::OK, Json(json!({ "ok": true, "deleted_id": id }))).into_response()
}

async fn resolve_invoice_qr(
    State(s): State<AppState>,
    Json(payload): Json<serde_json::Value>,
) -> Response {
    let raw = payload
        .get("qr")
        .or_else(|| payload.get("value"))
        .or_else(|| payload.get("code"))
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim();
    if raw.is_empty() {
        return bad_req("QR payload is required");
    }
    let invoices = s.db.list_invoices().unwrap_or_default();
    let matched = invoices.into_iter().find(|inv| {
        inv.invoice_no.eq_ignore_ascii_case(raw)
            || raw.contains(&inv.invoice_no)
            || raw.parse::<i64>().ok() == Some(inv.id)
    });
    match matched {
        Some(inv) => (StatusCode::OK, Json(ApiEnvelope::ok(inv))).into_response(),
        None => (
            StatusCode::NOT_FOUND,
            Json(json!({ "ok": false, "error": DomainError::not_found("Invoice") })),
        )
            .into_response(),
    }
}

async fn list_customer_rolling_list(
    State(s): State<AppState>,
    Path(customer_id): Path<i64>,
) -> Response {
    let Ok(conn) = s.db.lock() else {
        return db_err(DomainError::validation("Database lock error"));
    };
    let mut items = Vec::new();
    if let Ok(mut stmt) = conn.prepare(
        "SELECT id, customer_id, product_id, product_name, pack_size, qty, status, notes_json, created_at, updated_at
         FROM customer_rolling_list
         WHERE customer_id = ?1 AND COALESCE(status, 'ACTIVE') != 'DELETED'
         ORDER BY id DESC",
    ) {
        if let Ok(rows) = stmt.query_map(rusqlite::params![customer_id], |r| {
            let notes_raw: Option<String> = r.get(7)?;
            let notes: serde_json::Value = notes_raw
                .as_deref()
                .and_then(|j| serde_json::from_str(j).ok())
                .unwrap_or_else(|| json!([]));
            Ok(json!({
                "id": r.get::<_, i64>(0)?,
                "customer_id": r.get::<_, i64>(1)?,
                "product_id": r.get::<_, Option<i64>>(2)?,
                "product_name": r.get::<_, String>(3)?,
                "pack_size": r.get::<_, Option<String>>(4)?,
                "qty": r.get::<_, f64>(5)?,
                "status": r.get::<_, String>(6)?,
                "notes": notes,
                "created_at": r.get::<_, String>(8)?,
                "updated_at": r.get::<_, String>(9)?,
            }))
        }) {
            items = rows.flatten().collect();
        }
    }
    (StatusCode::OK, Json(ApiEnvelope::ok(items))).into_response()
}

async fn add_rolling_list_item(
    State(s): State<AppState>,
    Json(payload): Json<serde_json::Value>,
) -> Response {
    let customer_id = payload
        .get("customer_id")
        .or_else(|| payload.get("customerId"))
        .and_then(|v| v.as_i64().or_else(|| v.as_str().and_then(|st| st.parse::<i64>().ok())))
        .unwrap_or(0);
    let product_id = payload
        .get("product_id")
        .and_then(|v| v.as_i64().or_else(|| v.as_str().and_then(|st| st.parse::<i64>().ok())));
    let product_name = payload
        .get("product_name")
        .or_else(|| payload.get("name"))
        .and_then(|v| v.as_str())
        .map(|st| st.trim().to_string())
        .unwrap_or_default();
    let pack_size = payload.get("pack_size").and_then(|v| v.as_str()).map(|st| st.to_string());
    let qty = payload
        .get("qty")
        .and_then(|v| v.as_f64().or_else(|| v.as_str().and_then(|st| st.parse::<f64>().ok())))
        .unwrap_or(1.0);
    if customer_id <= 0 || product_name.is_empty() {
        return bad_req("customer_id and product_name are required");
    }
    let Ok(conn) = s.db.lock() else {
        return db_err(DomainError::validation("Database lock error"));
    };
    match conn.execute(
        "INSERT INTO customer_rolling_list (customer_id, product_id, product_name, pack_size, qty, status, notes_json)
         VALUES (?1, ?2, ?3, ?4, ?5, 'ACTIVE', '[]')",
        rusqlite::params![customer_id, product_id, product_name, pack_size, qty],
    ) {
        Ok(_) => {
            let id = conn.last_insert_rowid();
            (
                StatusCode::CREATED,
                Json(ApiEnvelope::ok(json!({
                    "id": id,
                    "customer_id": customer_id,
                    "product_id": product_id,
                    "product_name": product_name,
                    "pack_size": pack_size,
                    "qty": qty,
                    "status": "ACTIVE",
                    "notes": [],
                }))),
            )
                .into_response()
        }
        Err(e) => db_err(DomainError::validation(e.to_string())),
    }
}

async fn update_rolling_list_item(
    State(s): State<AppState>,
    Path(item_id): Path<i64>,
    Json(payload): Json<serde_json::Value>,
) -> Response {
    let Ok(conn) = s.db.lock() else {
        return db_err(DomainError::validation("Database lock error"));
    };
    if let Some(status) = payload.get("status").and_then(|v| v.as_str()) {
        let _ = conn.execute(
            "UPDATE customer_rolling_list SET status = ?1, updated_at = CURRENT_TIMESTAMP WHERE id = ?2",
            rusqlite::params![status, item_id],
        );
    }
    if let Some(qty) = payload
        .get("qty")
        .and_then(|v| v.as_f64().or_else(|| v.as_str().and_then(|st| st.parse::<f64>().ok())))
    {
        let _ = conn.execute(
            "UPDATE customer_rolling_list SET qty = ?1, updated_at = CURRENT_TIMESTAMP WHERE id = ?2",
            rusqlite::params![qty, item_id],
        );
    }
    (
        StatusCode::OK,
        Json(ApiEnvelope::ok(json!({ "id": item_id, "updated": true }))),
    )
        .into_response()
}

async fn delete_rolling_list_item(
    State(s): State<AppState>,
    Path(item_id): Path<i64>,
) -> Response {
    let Ok(conn) = s.db.lock() else {
        return db_err(DomainError::validation("Database lock error"));
    };
    let _ = conn.execute(
        "DELETE FROM customer_rolling_list WHERE id = ?1",
        rusqlite::params![item_id],
    );
    (
        StatusCode::OK,
        Json(json!({ "ok": true, "deleted_id": item_id })),
    )
        .into_response()
}

async fn add_rolling_list_note(
    State(s): State<AppState>,
    Path(item_id): Path<i64>,
    Json(payload): Json<serde_json::Value>,
) -> Response {
    let Ok(conn) = s.db.lock() else {
        return db_err(DomainError::validation("Database lock error"));
    };
    let existing_raw: String = conn
        .query_row(
            "SELECT COALESCE(notes_json, '[]') FROM customer_rolling_list WHERE id = ?1",
            rusqlite::params![item_id],
            |r| r.get(0),
        )
        .unwrap_or_else(|_| "[]".to_string());
    let mut notes: Vec<serde_json::Value> =
        serde_json::from_str(&existing_raw).unwrap_or_default();
    notes.push(payload);
    let new_raw = serde_json::to_string(&notes).unwrap_or_else(|_| "[]".to_string());
    let _ = conn.execute(
        "UPDATE customer_rolling_list SET notes_json = ?1, updated_at = CURRENT_TIMESTAMP WHERE id = ?2",
        rusqlite::params![new_raw, item_id],
    );
    (
        StatusCode::OK,
        Json(ApiEnvelope::ok(json!({ "id": item_id, "notes": notes }))),
    )
        .into_response()
}

async fn create_or_append_manifest(
    State(s): State<AppState>,
    Json(payload): Json<serde_json::Value>,
) -> Response {
    let title = payload
        .get("title")
        .and_then(|v| v.as_str())
        .unwrap_or("Plant Dispatch Manifest")
        .to_string();
    let order_ids_json = serde_json::to_string(
        payload.get("order_ids").unwrap_or(&json!([])),
    )
    .unwrap_or_else(|_| "[]".to_string());
    let share_token = payload
        .get("share_token")
        .and_then(|v| v.as_str())
        .filter(|st| !st.trim().is_empty())
        .map(|st| st.trim().to_string())
        .unwrap_or_else(|| {
            let ms = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis())
                .unwrap_or(0);
            format!("MF{:X}", ms & 0xFFFF_FFFF)
        });
    let Ok(conn) = s.db.lock() else {
        return db_err(DomainError::validation("Database lock error"));
    };
    match conn.execute(
        "INSERT INTO order_manifests (share_token, title, status, order_ids_json)
         VALUES (?1, ?2, 'active', ?3)",
        rusqlite::params![share_token, title, order_ids_json],
    ) {
        Ok(_) => {
            let id = conn.last_insert_rowid();
            (
                StatusCode::CREATED,
                Json(ApiEnvelope::ok(json!({
                    "id": id,
                    "share_token": share_token,
                    "title": title,
                    "status": "active",
                }))),
            )
                .into_response()
        }
        Err(e) => db_err(DomainError::validation(e.to_string())),
    }
}

async fn get_order_manifest(State(s): State<AppState>, Path(id): Path<i64>) -> Response {
    let Ok(conn) = s.db.lock() else {
        return db_err(DomainError::validation("Database lock error"));
    };
    let row: Result<(i64, String, Option<String>, String, Option<String>, Option<String>, String), rusqlite::Error> = conn.query_row(
        "SELECT id, share_token, title, COALESCE(status, 'active'), order_ids_json, submission_json, created_at
         FROM order_manifests WHERE id = ?1",
        rusqlite::params![id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?)),
    );
    match row {
        Ok((id, share_token, title, status, order_ids_json, submission_json, created_at)) => {
            (
                StatusCode::OK,
                Json(ApiEnvelope::ok(json!({
                    "id": id,
                    "share_token": share_token,
                    "title": title,
                    "status": status,
                    "order_ids": order_ids_json.as_deref().and_then(|j| serde_json::from_str::<serde_json::Value>(j).ok()).unwrap_or_else(|| json!([])),
                    "submission": submission_json.as_deref().and_then(|j| serde_json::from_str::<serde_json::Value>(j).ok()).unwrap_or(serde_json::Value::Null),
                    "created_at": created_at,
                }))),
            )
                .into_response()
        }
        Err(rusqlite::Error::QueryReturnedNoRows) => (
            StatusCode::NOT_FOUND,
            Json(json!({ "ok": false, "error": DomainError::not_found("Order manifest") })),
        )
            .into_response(),
        Err(e) => db_err(DomainError::validation(e.to_string())),
    }
}

async fn update_order_manifest(
    State(s): State<AppState>,
    Path(id): Path<i64>,
    Json(payload): Json<serde_json::Value>,
) -> Response {
    {
        let Ok(conn) = s.db.lock() else {
            return db_err(DomainError::validation("Database lock error"));
        };
        if let Some(status) = payload.get("status").and_then(|v| v.as_str()) {
            let _ = conn.execute(
                "UPDATE order_manifests SET status = ?1, updated_at = CURRENT_TIMESTAMP WHERE id = ?2",
                rusqlite::params![status, id],
            );
        }
        if let Some(title) = payload.get("title").and_then(|v| v.as_str()) {
            let _ = conn.execute(
                "UPDATE order_manifests SET title = ?1, updated_at = CURRENT_TIMESTAMP WHERE id = ?2",
                rusqlite::params![title, id],
            );
        }
    }
    get_order_manifest(State(s), Path(id)).await
}

async fn delete_order_manifest(State(s): State<AppState>, Path(id): Path<i64>) -> Response {
    let Ok(conn) = s.db.lock() else {
        return db_err(DomainError::validation("Database lock error"));
    };
    let deleted = conn
        .execute("DELETE FROM order_manifests WHERE id = ?1", rusqlite::params![id])
        .unwrap_or(0);
    if deleted == 0 {
        return (
            StatusCode::NOT_FOUND,
            Json(json!({ "ok": false, "error": DomainError::not_found("Order manifest") })),
        )
            .into_response();
    }
    (StatusCode::OK, Json(json!({ "ok": true, "deleted_id": id }))).into_response()
}
