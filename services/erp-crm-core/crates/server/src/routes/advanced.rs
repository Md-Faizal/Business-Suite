//! Advanced ERP+CRM routes:
//! - `POST /api/v1/billing/calculate` (server-side GST & multi-discount calculation)
//! - `POST /api/v1/estimates/:id/convert-to-order` (atomic conversion)
//! - `POST /api/v1/orders/:id/convert-to-invoice` (atomic conversion)
//! - `GET  /api/v1/analytics/aging` (receivable aging buckets)
//! - `GET  /api/v1/products/search?q=...` (parameterized catalog search)
//! - `GET/POST /api/v1/contacts/:id/access` (worker scoping)
//! - `GET/POST /api/v1/manufacturing/formulas`
//! - `GET/POST /api/v1/manufacturing/purchase-orders`
//! - `GET/POST /api/v1/directory/documents`

use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use erp_shared_kernel::{ApiEnvelope, DomainError};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::AppState;

#[derive(Deserialize)]
pub struct CalcLineItem {
    pub qty: f64,
    pub rate: f64,
    #[serde(default)]
    pub discount_1_percent: f64,
    #[serde(default)]
    pub discount_2_percent: f64,
    #[serde(default)]
    pub gst_percent: f64,
}

#[derive(Deserialize)]
pub struct CalcRequest {
    pub items: Vec<CalcLineItem>,
}

#[derive(Serialize)]
pub struct CalcResult {
    pub subtotal: f64,
    pub total_discount: f64,
    pub taxable_amount: f64,
    pub total_gst: f64,
    pub sgst: f64,
    pub cgst: f64,
    pub round_off: f64,
    pub grand_total: f64,
}

#[derive(Deserialize)]
pub struct SearchQuery {
    pub q: Option<String>,
}

#[derive(Deserialize)]
pub struct ContactAccessInput {
    pub user_id: String,
    #[serde(default)]
    pub exclude_from_stats: bool,
    #[serde(default)]
    pub disable_duplex_export: bool,
}

#[derive(Deserialize)]
pub struct FormulaInput {
    pub name: String,
    pub product_id: Option<i64>,
    #[serde(default)]
    pub batch_size: f64,
    pub uom: Option<String>,
    pub notes: Option<String>,
}

#[derive(Deserialize)]
pub struct PurchaseOrderInput {
    pub supplier_name: String,
    pub po_no: String,
    #[serde(default)]
    pub total_amount: f64,
    pub status: Option<String>,
}

#[derive(Deserialize)]
pub struct VaultDocInput {
    pub title: String,
    pub category: Option<String>,
    pub file_ref: Option<String>,
    pub notes: Option<String>,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/billing/calculate", post(calculate_bill))
        .route(
            "/estimates/:id/convert-to-order",
            post(convert_estimate_to_order),
        )
        .route(
            "/orders/:id/convert-to-invoice",
            post(convert_order_to_invoice),
        )
        .route("/analytics/aging", get(analytics_aging))
        .route("/products/search", get(search_products))
        .route(
            "/contacts/:id/access",
            get(list_contact_access).post(upsert_contact_access),
        )
        .route(
            "/manufacturing/formulas",
            get(list_formulas).post(create_formula),
        )
        .route(
            "/manufacturing/purchase-orders",
            get(list_purchase_orders).post(create_purchase_order),
        )
        .route(
            "/directory/documents",
            get(list_vault_docs).post(create_vault_doc),
        )
}

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

fn db_err(err: DomainError) -> Response {
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        Json(json!({ "ok": false, "error": err })),
    )
        .into_response()
}

fn bad_req(msg: &str) -> Response {
    (
        StatusCode::BAD_REQUEST,
        Json(json!({ "ok": false, "error": DomainError::validation(msg) })),
    )
        .into_response()
}

async fn calculate_bill(Json(req): Json<CalcRequest>) -> Response {
    if req.items.is_empty() {
        return bad_req("items cannot be empty");
    }
    let mut subtotal = 0.0;
    let mut total_discount = 0.0;
    let mut total_gst = 0.0;

    for item in &req.items {
        if item.qty < 0.0 || item.rate < 0.0 {
            return bad_req("qty and rate must be non-negative");
        }
        let line_gross = item.qty * item.rate;
        let d1 = line_gross * (item.discount_1_percent / 100.0);
        let after_d1 = line_gross - d1;
        let d2 = after_d1 * (item.discount_2_percent / 100.0);
        let taxable = after_d1 - d2;
        let gst = taxable * (item.gst_percent / 100.0);

        subtotal += line_gross;
        total_discount += d1 + d2;
        total_gst += gst;
    }

    let taxable_amount = round2(subtotal - total_discount);
    let total_gst = round2(total_gst);
    let raw_total = taxable_amount + total_gst;
    let grand_total = raw_total.round();
    let round_off = round2(grand_total - raw_total);

    (
        StatusCode::OK,
        Json(ApiEnvelope::ok(CalcResult {
            subtotal: round2(subtotal),
            total_discount: round2(total_discount),
            taxable_amount,
            total_gst,
            sgst: round2(total_gst / 2.0),
            cgst: round2(total_gst / 2.0),
            round_off,
            grand_total,
        })),
    )
        .into_response()
}

async fn convert_estimate_to_order(State(s): State<AppState>, Path(id): Path<i64>) -> Response {
    match s.db.convert_estimate_to_order(id) {
        Ok(Some(order)) => (StatusCode::CREATED, Json(ApiEnvelope::ok(order))).into_response(),
        Ok(None) => (
            StatusCode::NOT_FOUND,
            Json(json!({ "ok": false, "error": DomainError::not_found("Estimate") })),
        )
            .into_response(),
        Err(e) => db_err(e),
    }
}

async fn convert_order_to_invoice(State(s): State<AppState>, Path(id): Path<i64>) -> Response {
    match s.db.convert_order_to_invoice(id) {
        Ok(Some(inv)) => (StatusCode::CREATED, Json(ApiEnvelope::ok(inv))).into_response(),
        Ok(None) => (
            StatusCode::NOT_FOUND,
            Json(json!({ "ok": false, "error": DomainError::not_found("Order") })),
        )
            .into_response(),
        Err(e) => db_err(e),
    }
}

async fn analytics_aging(State(s): State<AppState>) -> Response {
    match s.db.get_aging_report() {
        Ok(report) => (StatusCode::OK, Json(ApiEnvelope::ok(report))).into_response(),
        Err(e) => db_err(e),
    }
}

async fn search_products(State(s): State<AppState>, Query(query): Query<SearchQuery>) -> Response {
    let q = query.q.unwrap_or_default();
    match s.db.search_products(&q) {
        Ok(items) => (StatusCode::OK, Json(ApiEnvelope::ok(items))).into_response(),
        Err(e) => db_err(e),
    }
}

async fn list_contact_access(State(s): State<AppState>, Path(id): Path<i64>) -> Response {
    match s.db.list_contact_access(id) {
        Ok(items) => (StatusCode::OK, Json(ApiEnvelope::ok(items))).into_response(),
        Err(e) => db_err(e),
    }
}

async fn upsert_contact_access(
    State(s): State<AppState>,
    Path(id): Path<i64>,
    Json(input): Json<ContactAccessInput>,
) -> Response {
    if input.user_id.trim().is_empty() {
        return bad_req("user_id is required");
    }
    match s.db.upsert_contact_access(
        id,
        &input.user_id,
        input.exclude_from_stats,
        input.disable_duplex_export,
    ) {
        Ok(rec) => (StatusCode::OK, Json(ApiEnvelope::ok(rec))).into_response(),
        Err(e) => db_err(e),
    }
}

async fn list_formulas(State(s): State<AppState>) -> Response {
    match s.db.list_formulas() {
        Ok(items) => (StatusCode::OK, Json(ApiEnvelope::ok(items))).into_response(),
        Err(e) => db_err(e),
    }
}

async fn create_formula(State(s): State<AppState>, Json(input): Json<FormulaInput>) -> Response {
    if input.name.trim().is_empty() {
        return bad_req("Formula name is required");
    }
    match s.db.create_formula(
        &input.name,
        input.product_id,
        input.batch_size,
        input.uom.as_deref().unwrap_or("KG"),
        input.notes.as_deref(),
    ) {
        Ok(rec) => (StatusCode::CREATED, Json(ApiEnvelope::ok(rec))).into_response(),
        Err(e) => db_err(e),
    }
}

async fn list_purchase_orders(State(s): State<AppState>) -> Response {
    match s.db.list_purchase_orders() {
        Ok(items) => (StatusCode::OK, Json(ApiEnvelope::ok(items))).into_response(),
        Err(e) => db_err(e),
    }
}

async fn create_purchase_order(
    State(s): State<AppState>,
    Json(input): Json<PurchaseOrderInput>,
) -> Response {
    if input.supplier_name.trim().is_empty() || input.po_no.trim().is_empty() {
        return bad_req("supplier_name and po_no are required");
    }
    match s.db.create_purchase_order(
        &input.supplier_name,
        &input.po_no,
        input.total_amount,
        input.status.as_deref().unwrap_or("DRAFT"),
    ) {
        Ok(rec) => (StatusCode::CREATED, Json(ApiEnvelope::ok(rec))).into_response(),
        Err(e) => db_err(e),
    }
}

async fn list_vault_docs(State(s): State<AppState>) -> Response {
    match s.db.list_vault_docs() {
        Ok(items) => (StatusCode::OK, Json(ApiEnvelope::ok(items))).into_response(),
        Err(e) => db_err(e),
    }
}

async fn create_vault_doc(State(s): State<AppState>, Json(input): Json<VaultDocInput>) -> Response {
    if input.title.trim().is_empty() {
        return bad_req("Document title is required");
    }
    match s.db.create_vault_doc(
        &input.title,
        input.category.as_deref().unwrap_or("General"),
        input.file_ref.as_deref(),
        input.notes.as_deref(),
    ) {
        Ok(rec) => (StatusCode::CREATED, Json(ApiEnvelope::ok(rec))).into_response(),
        Err(e) => db_err(e),
    }
}
