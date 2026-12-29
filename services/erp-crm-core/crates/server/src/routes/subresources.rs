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
        .route("/orders/rolling-list", get(order_rolling_list))
        .route("/orders/rolling-list/counts", get(order_rolling_counts))
        .route("/orders/manifests", get(list_order_manifests))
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

async fn list_order_manifests() -> Response {
    (StatusCode::OK, Json(ApiEnvelope::ok(json!([])))).into_response()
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
