//! Remaining backend parity routes:
//! - `POST /api/v1/auth/refresh` (rotating DB-backed refresh token)
//! - `GET/POST /api/v1/contacts/:id/shipments`
//! - `POST /api/v1/batches/:id/deplete` (atomic `units_sold` increment)
//! - `GET /api/v1/analytics/customer-health`
//! - `GET/POST /api/v1/manufacturing/supplier-payments`

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use erp_shared_kernel::{ApiEnvelope, DomainError};
use serde::Deserialize;
use serde_json::json;

use crate::auth::{sign_jwt, AuthClaims};
use crate::AppState;

const TOKEN_TTL_SECS: u64 = 60 * 60 * 24;

#[derive(Deserialize)]
pub struct RefreshRequest {
    pub refresh_token: String,
}

#[derive(Deserialize)]
pub struct ShipmentInput {
    pub carrier: Option<String>,
    pub tracking_no: Option<String>,
    pub status: Option<String>,
    pub notes: Option<String>,
}

#[derive(Deserialize)]
pub struct DepleteInput {
    pub qty: i64,
}

#[derive(Deserialize)]
pub struct SupplierPaymentInput {
    pub supplier_name: String,
    pub amount: f64,
    pub reference_no: Option<String>,
    pub payment_date: Option<String>,
}

pub fn public_router() -> Router<AppState> {
    Router::new()
        .route("/auth/refresh", post(refresh_token))
        .route("/public/ledger/:token", get(public_get_ledger))
        .route("/public/ledger/:token/pdf", get(public_get_ledger_pdf))
        .route("/public/ledger/:token/items", get(public_get_customer_items))
        .route(
            "/public/ledger/:token/invoice/:invoice_id/pdf",
            get(public_get_invoice_pdf),
        )
        .route(
            "/public/ledger/:token/payment/:payment_id/pdf",
            get(public_get_payment_pdf),
        )
        .route(
            "/public/ledger/:token/merged-pdf",
            post(public_get_merged_pdf),
        )
        .route(
            "/public/ledger/invoice-pdf",
            post(crate::routes::documents::preview_invoice_pdf),
        )
        .route("/public/ledger/events", post(public_track_ledger_event))
        .route("/public/orders", post(public_submit_order))
        .route(
            "/orders/public/manifest/:token",
            get(public_get_order_manifest),
        )
        .route(
            "/orders/public/manifest/:token/submit",
            post(public_submit_order_manifest),
        )
        .route("/public/payments/:code", get(public_get_payment_link))
        .route(
            "/public/payments/:code/confirm",
            post(public_confirm_payment_link),
        )
        .route(
            "/public/payments/:code/receipt.pdf",
            get(public_get_payment_receipt_pdf),
        )
        .route(
            "/public/payments/razorpay/create-order",
            post(public_razorpay_create_order),
        )
        .route(
            "/public/payments/razorpay/verify",
            post(public_razorpay_verify),
        )
}

pub fn protected_router() -> Router<AppState> {
    Router::new()
        .route(
            "/contacts/:id/shipments",
            get(list_shipments).post(create_shipment),
        )
        .route("/batches/:id/deplete", post(deplete_batch))
        .route("/analytics/customer-health", get(customer_health))
        .route(
            "/manufacturing/supplier-payments",
            get(list_supplier_payments).post(create_supplier_payment),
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

async fn refresh_token(State(s): State<AppState>, Json(req): Json<RefreshRequest>) -> Response {
    let Some(secret) = s.config.jwt_secret.as_deref() else {
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(json!({
                "ok": false,
                "error": { "code": "AUTH_NOT_CONFIGURED", "message": "ERP_JWT_SECRET required" }
            })),
        )
            .into_response();
    };
    let tok = req.refresh_token.trim();
    if tok.is_empty() {
        return bad_req("refresh_token is required");
    }
    match s.db.consume_and_rotate_refresh_token(tok) {
        Ok(Some((user_id, role, new_refresh))) => {
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            let access_token = sign_jwt(
                &AuthClaims {
                    sub: user_id.clone(),
                    role: role.clone(),
                    exp: now + TOKEN_TTL_SECS,
                },
                secret,
            );
            (
                StatusCode::OK,
                Json(ApiEnvelope::ok(json!({
                    "access_token": access_token,
                    "refresh_token": new_refresh,
                    "token_type": "Bearer",
                    "expires_in": TOKEN_TTL_SECS,
                    "user": { "id": user_id, "role": role }
                }))),
            )
                .into_response()
        }
        Ok(None) => (
            StatusCode::UNAUTHORIZED,
            Json(json!({
                "ok": false,
                "error": { "code": "INVALID_REFRESH_TOKEN", "message": "Refresh token invalid or already used" }
            })),
        )
            .into_response(),
        Err(e) => db_err(e),
    }
}

async fn list_shipments(State(s): State<AppState>, Path(customer_id): Path<i64>) -> Response {
    match s.db.list_shipments(customer_id) {
        Ok(rows) => (StatusCode::OK, Json(ApiEnvelope::ok(rows))).into_response(),
        Err(e) => db_err(e),
    }
}

async fn create_shipment(
    State(s): State<AppState>,
    Path(customer_id): Path<i64>,
    Json(input): Json<ShipmentInput>,
) -> Response {
    match s.db.create_shipment(
        customer_id,
        input.carrier.as_deref(),
        input.tracking_no.as_deref(),
        input.status.as_deref().unwrap_or("DISPATCHED"),
        input.notes.as_deref(),
    ) {
        Ok(rec) => (StatusCode::CREATED, Json(ApiEnvelope::ok(rec))).into_response(),
        Err(e) => db_err(e),
    }
}

async fn deplete_batch(
    State(s): State<AppState>,
    Path(batch_id): Path<i64>,
    Json(input): Json<DepleteInput>,
) -> Response {
    if input.qty <= 0 {
        return bad_req("qty must be positive");
    }
    match s.db.deplete_batch(batch_id, input.qty) {
        Ok(Some(rec)) => (StatusCode::OK, Json(ApiEnvelope::ok(rec))).into_response(),
        Ok(None) => (
            StatusCode::NOT_FOUND,
            Json(json!({ "ok": false, "error": DomainError::not_found("Batch") })),
        )
            .into_response(),
        Err(e) => db_err(e),
    }
}

async fn customer_health(State(s): State<AppState>) -> Response {
    match s.db.get_customer_health() {
        Ok(rows) => (StatusCode::OK, Json(ApiEnvelope::ok(rows))).into_response(),
        Err(e) => db_err(e),
    }
}

async fn list_supplier_payments(State(s): State<AppState>) -> Response {
    match s.db.list_supplier_payments() {
        Ok(rows) => (StatusCode::OK, Json(ApiEnvelope::ok(rows))).into_response(),
        Err(e) => db_err(e),
    }
}

async fn create_supplier_payment(
    State(s): State<AppState>,
    Json(input): Json<SupplierPaymentInput>,
) -> Response {
    if input.supplier_name.trim().is_empty() || input.amount <= 0.0 {
        return bad_req("supplier_name is required and amount must be positive");
    }
    match s.db.create_supplier_payment(
        &input.supplier_name,
        input.amount,
        input.reference_no.as_deref(),
        input.payment_date.as_deref(),
    ) {
        Ok(rec) => (StatusCode::CREATED, Json(ApiEnvelope::ok(rec))).into_response(),
        Err(e) => db_err(e),
    }
}

async fn public_get_ledger(State(s): State<AppState>, Path(token): Path<String>) -> Response {
    let trimmed = token.trim();
    if trimmed.is_empty() {
        return bad_req("Ledger token is required");
    }
    let contacts = match s.db.list_contacts() {
        Ok(c) => c,
        Err(e) => return db_err(e),
    };
    let contact = contacts.into_iter().find(|c| {
        c.ledger_token
            .as_deref()
            .map(|t| t.eq_ignore_ascii_case(trimmed))
            .unwrap_or(false)
            || trimmed.parse::<i64>().ok() == Some(c.id)
    });
    let Some(c) = contact else {
        return (
            StatusCode::NOT_FOUND,
            Json(json!({ "ok": false, "error": DomainError::not_found("Customer ledger") })),
        )
            .into_response();
    };

    let invoices = s.db.list_invoices().unwrap_or_default();
    let payments = s.db.list_payments().unwrap_or_default();
    let mut items_map = s.db.list_all_invoice_items_map().unwrap_or_default();

    let cust_invoices: Vec<serde_json::Value> = invoices
        .iter()
        .filter(|inv| inv.customer_id == c.id)
        .map(|inv| {
            let items = items_map.remove(&inv.id).unwrap_or_default();
            json!({
                "id": inv.id,
                "invoice_no": inv.invoice_no,
                "invoice_date": inv.invoice_date,
                "bill_date": inv.invoice_date,
                "date": inv.invoice_date.clone().unwrap_or_else(|| inv.created_at.clone()),
                "due_date": inv.due_date,
                "total_amount": inv.total_amount,
                "total_discount": inv.total_discount,
                "total_gst": inv.total_gst,
                "round_off": inv.round_off,
                "grand_total": inv.grand_total,
                "total": inv.grand_total,
                "amount": inv.grand_total,
                "notes": inv.notes,
                "created_at": inv.created_at,
                "items": items,
            })
        })
        .collect();

    let cust_payments: Vec<serde_json::Value> = payments
        .iter()
        .filter(|p| p.customer_id == c.id)
        .map(|p| {
            json!({
                "id": p.id,
                "type": p.payment_type,
                "amount": p.amount,
                "credit_amount": p.credit_amount,
                "reason": p.reason,
                "payment_medium": p.payment_medium,
                "reference_number": p.reference_number,
                "payment_date": p.payment_date,
                "date": p.payment_date.clone().unwrap_or_else(|| p.created_at.clone()),
                "invoice_id": p.invoice_id,
                "notes": p.notes,
                "created_at": p.created_at,
            })
        })
        .collect();

    let total_billed: f64 = invoices
        .iter()
        .filter(|inv| inv.customer_id == c.id)
        .map(|inv| inv.grand_total)
        .sum();
    let total_paid: f64 = payments
        .iter()
        .filter(|p| p.customer_id == c.id)
        .map(|p| {
            if p.payment_type.eq_ignore_ascii_case("CREDIT_NOTE") {
                if p.credit_amount > 0.0 { p.credit_amount } else { p.amount }
            } else {
                p.amount
            }
        })
        .sum();
    let balance_due = c.opening_balance + total_billed - total_paid;

    let settings_map: std::collections::HashMap<String, String> = s
        .db
        .list_settings()
        .unwrap_or_default()
        .into_iter()
        .map(|row| (row.setting_key, row.setting_value))
        .collect();

    let bank = json!({
        "company_name": settings_map.get("company_name").or_else(|| settings_map.get("company_legal_name")).cloned().unwrap_or_default(),
        "account_holder": settings_map.get("bank_account_holder").or_else(|| settings_map.get("company_name")).or_else(|| settings_map.get("company_legal_name")).cloned().unwrap_or_default(),
        "account_number": settings_map.get("bank_account_number").cloned().unwrap_or_default(),
        "ifsc": settings_map.get("bank_ifsc").cloned().unwrap_or_default(),
        "account_type": settings_map.get("bank_account_type").cloned().unwrap_or_default(),
        "branch": settings_map.get("bank_branch").cloned().unwrap_or_default(),
        "upi_id": settings_map.get("payment_upi_id")
            .filter(|v| !v.trim().is_empty())
            .or_else(|| settings_map.get("bank_upi_id").filter(|v| !v.trim().is_empty()))
            .or_else(|| settings_map.get("upi_id").filter(|v| !v.trim().is_empty()))
            .cloned()
            .unwrap_or_default(),
        "mmid": settings_map.get("bank_mmid").cloned().unwrap_or_default(),
        "show_mmid": settings_map.get("bank_show_mmid").cloned().unwrap_or_else(|| "true".to_string()),
    });

    let cust_orders: Vec<serde_json::Value> = s
        .db
        .list_orders()
        .unwrap_or_default()
        .into_iter()
        .filter(|o| o.get("customer_id").and_then(|v| v.as_i64()) == Some(c.id))
        .collect();

    (
        StatusCode::OK,
        Json(ApiEnvelope::ok(json!({
            "customer": {
                "id": c.id,
                "name": c.name,
                "phone": c.phone,
                "email": c.email,
                "address": c.address,
                "gstin": c.gstin,
                "opening_balance": c.opening_balance,
                "current_due": balance_due,
                "ledger_token": c.ledger_token,
            },
            "bank": bank,
            "bank_details": bank,
            "summary": {
                "opening_balance": c.opening_balance,
                "total_billed": total_billed,
                "total_paid": total_paid,
                "balance_due": balance_due,
            },
            "invoices": cust_invoices.clone(),
            "payments": cust_payments,
            "orders": cust_orders,
            // Legacy compatibility aliases for customer-ledger.html
            "bills": cust_invoices,
        }))),
    )
        .into_response()
}

async fn public_get_ledger_pdf(
    State(s): State<AppState>,
    Path(token): Path<String>,
) -> Response {
    use erp_documents::core_documents::pdf::{
        render_ledger_pdf, LedgerBillInput, LedgerCustomerInput, LedgerPaymentInput,
        LedgerPdfRequest,
    };
    use std::collections::HashMap;

    let trimmed = token.trim();
    let contacts = match s.db.list_contacts() {
        Ok(c) => c,
        Err(e) => return db_err(e),
    };
    let Some(contact) = contacts.into_iter().find(|c| {
        c.ledger_token
            .as_deref()
            .map(|t| t.eq_ignore_ascii_case(trimmed))
            .unwrap_or(false)
            || trimmed.parse::<i64>().ok() == Some(c.id)
    }) else {
        return (
            StatusCode::NOT_FOUND,
            Json(json!({ "ok": false, "error": DomainError::not_found("Customer ledger") })),
        )
            .into_response();
    };

    let invoices = s.db.list_invoices().unwrap_or_default();
    let payments = s.db.list_payments().unwrap_or_default();

    let bills = invoices
        .iter()
        .filter(|inv| inv.customer_id == contact.id)
        .map(|inv| LedgerBillInput {
            id: inv.id.to_string(),
            invoice_no: inv.invoice_no.clone(),
            date: inv.invoice_date.clone().unwrap_or_else(|| inv.created_at.clone()),
            due_date: inv.due_date.clone(),
            amount: inv.grand_total,
        })
        .collect();

    let ledger_payments = payments
        .iter()
        .filter(|p| p.customer_id == contact.id)
        .map(|p| LedgerPaymentInput {
            id: p.id.to_string(),
            reference_no: p.reference_number.clone().unwrap_or_default(),
            date: p.payment_date.clone().unwrap_or_else(|| p.created_at.clone()),
            amount: if p.payment_type.eq_ignore_ascii_case("CREDIT_NOTE") {
                if p.credit_amount > 0.0 { p.credit_amount } else { p.amount }
            } else {
                p.amount
            },
            is_credit_note: p.payment_type.eq_ignore_ascii_case("CREDIT_NOTE"),
            payment_medium: p.payment_medium.clone(),
        })
        .collect();

    let request = LedgerPdfRequest {
        scope: "single".to_string(),
        mode: "consolidated".to_string(),
        period_label: String::new(),
        period_from: None,
        period_to: None,
        generated_at: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs().to_string())
            .unwrap_or_default(),
        base_url: "https://uca.faizal.uk".to_string(),
        time_filter: "all".to_string(),
        custom_month: String::new(),
        custom_year: String::new(),
        search: String::new(),
        current_date_days: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| (d.as_secs() / 86_400) as i64)
            .unwrap_or(0),
        app_settings: HashMap::new(),
        customers: vec![LedgerCustomerInput {
            id: contact.id.to_string(),
            name: contact.name,
            phone: contact.phone.unwrap_or_default(),
            email: contact.email.unwrap_or_default(),
            address: contact.address.unwrap_or_default(),
            gstin: contact.gstin.unwrap_or_default(),
            ledger_token: contact.ledger_token.unwrap_or_default(),
            opening_balance: contact.opening_balance,
            credit_limit: None,
            bills,
            payments: ledger_payments,
        }],
    };

    match render_ledger_pdf(&request) {
        Ok(pdf) => (
            StatusCode::OK,
            [
                (axum::http::header::CONTENT_TYPE, "application/pdf"),
                (axum::http::header::CACHE_CONTROL, "no-store"),
                (axum::http::header::CONTENT_DISPOSITION, "inline"),
            ],
            pdf,
        )
            .into_response(),
        Err(error) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "ok": false, "error": { "code": "PDF_RENDER_FAILED", "message": error } })),
        )
            .into_response(),
    }
}

async fn public_track_ledger_event(
    State(s): State<AppState>,
    Json(payload): Json<serde_json::Value>,
) -> Response {
    let event_type = payload
        .get("event_type")
        .or_else(|| payload.get("eventType"))
        .and_then(|v| v.as_str())
        .unwrap_or("view")
        .to_string();
    let token = payload
        .get("token")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    let source = payload
        .get("source")
        .or_else(|| payload.get("src"))
        .and_then(|v| v.as_str())
        .unwrap_or("portal")
        .to_string();
    let contact_id = if !token.is_empty() {
        s.db.list_contacts().ok().and_then(|list| {
            list.into_iter()
                .find(|c| {
                    c.ledger_token
                        .as_deref()
                        .map(|t| t.eq_ignore_ascii_case(&token))
                        .unwrap_or(false)
                        || token.parse::<i64>().ok() == Some(c.id)
                })
                .map(|c| c.id)
        })
    } else {
        payload.get("contact_id").and_then(|v| v.as_i64())
    };
    let metadata_json = serde_json::to_string(&payload).unwrap_or_else(|_| "{}".to_string());
    if let Ok(conn) = s.db.lock() {
        let _ = conn.execute(
            "INSERT INTO ledger_events (contact_id, token, event_type, source, metadata_json)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            rusqlite::params![contact_id, token, event_type, source, metadata_json],
        );
    }
    tracing::info!(event_type = %event_type, contact_id = ?contact_id, "Public ledger event persisted");
    (
        StatusCode::OK,
        Json(ApiEnvelope::ok(json!({
            "recorded": true,
            "persisted": true,
            "event_type": event_type,
            "contact_id": contact_id,
        }))),
    )
        .into_response()
}

async fn public_get_order_manifest(
    State(s): State<AppState>,
    Path(token): Path<String>,
) -> Response {
    let trimmed = token.trim();
    let Ok(conn) = s.db.lock() else {
        return db_err(DomainError::validation("Database lock error"));
    };
    let row: Result<(i64, String, Option<String>, String, Option<String>, Option<String>, String), rusqlite::Error> = conn.query_row(
        "SELECT id, share_token, title, COALESCE(status, 'active'), order_ids_json, submission_json, created_at
         FROM order_manifests
         WHERE share_token = ?1",
        rusqlite::params![trimmed],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?)),
    );
    match row {
        Ok((id, share_token, title, status, order_ids_json, submission_json, created_at)) => {
            let order_ids: serde_json::Value = order_ids_json
                .as_deref()
                .and_then(|j| serde_json::from_str(j).ok())
                .unwrap_or_else(|| json!([]));
            let submission: serde_json::Value = submission_json
                .as_deref()
                .and_then(|j| serde_json::from_str(j).ok())
                .unwrap_or(serde_json::Value::Null);
            (
                StatusCode::OK,
                Json(ApiEnvelope::ok(json!({
                    "id": id,
                    "share_token": share_token,
                    "title": title,
                    "status": status,
                    "order_ids": order_ids,
                    "submission": submission,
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

async fn public_submit_order_manifest(
    State(s): State<AppState>,
    Path(token): Path<String>,
    Json(payload): Json<serde_json::Value>,
) -> Response {
    let trimmed = token.trim();
    let sub_json = serde_json::to_string(&payload).unwrap_or_else(|_| "{}".to_string());
    let Ok(conn) = s.db.lock() else {
        return db_err(DomainError::validation("Database lock error"));
    };
    let updated = conn
        .execute(
            "UPDATE order_manifests
             SET submission_json = ?1, status = 'submitted', updated_at = CURRENT_TIMESTAMP
             WHERE share_token = ?2",
            rusqlite::params![sub_json, trimmed],
        )
        .unwrap_or(0);
    if updated == 0 {
        return (
            StatusCode::NOT_FOUND,
            Json(json!({ "ok": false, "error": DomainError::not_found("Order manifest") })),
        )
            .into_response();
    }
    (
        StatusCode::OK,
        Json(ApiEnvelope::ok(json!({
            "submitted": true,
            "share_token": trimmed,
            "status": "submitted",
        }))),
    )
        .into_response()
}

async fn public_get_customer_items(
    State(s): State<AppState>,
    Path(token): Path<String>,
) -> Response {
    let trimmed = token.trim();
    let contacts = match s.db.list_contacts() {
        Ok(c) => c,
        Err(e) => return db_err(e),
    };
    let Some(contact) = contacts.into_iter().find(|c| {
        c.ledger_token
            .as_deref()
            .map(|t| t.eq_ignore_ascii_case(trimmed))
            .unwrap_or(false)
            || trimmed.parse::<i64>().ok() == Some(c.id)
    }) else {
        return (
            StatusCode::NOT_FOUND,
            Json(json!({ "ok": false, "error": DomainError::not_found("Customer") })),
        )
            .into_response();
    };

    let products = s.db.list_products().unwrap_or_default();
    let catalog: Vec<serde_json::Value> = products
        .into_iter()
        .map(|p| {
            let id = p.get("id").and_then(|v| v.as_i64()).unwrap_or(0);
            let name = p.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let category = p
                .get("category_name")
                .and_then(|v| v.as_str())
                .unwrap_or("General")
                .to_string();
            let raw_variants = p
                .get("variants")
                .and_then(|v| v.as_array())
                .cloned()
                .unwrap_or_default();
            let mut variants = Vec::new();
            let mut default_price = 0.0;
            let mut default_variant_id: Option<i64> = None;
            let mut default_batch_id: Option<i64> = None;
            for rv in raw_variants {
                let vid = rv.get("id").and_then(|v| v.as_i64()).unwrap_or(0);
                let val = rv.get("pack_size_value").and_then(|v| v.as_str()).unwrap_or("");
                let unit_type = rv.get("pack_size_type").and_then(|v| v.as_str()).unwrap_or("");
                let unit = format!("{val} {unit_type}").trim().to_string();
                let batches = rv
                    .get("batches")
                    .and_then(|v| v.as_array())
                    .cloned()
                    .unwrap_or_default();
                let first_batch = batches.first();
                let mrp = first_batch
                    .and_then(|b| b.get("mrp"))
                    .and_then(|v| v.as_f64())
                    .unwrap_or(0.0);
                let batch_id = first_batch.and_then(|b| b.get("id")).and_then(|v| v.as_i64());
                let batch_no = first_batch
                    .and_then(|b| b.get("batch_no"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                let exp_date = first_batch
                    .and_then(|b| b.get("exp_date"))
                    .and_then(|v| v.as_str())
                    .map(String::from);
                if default_variant_id.is_none() {
                    default_variant_id = Some(vid);
                    default_batch_id = batch_id;
                    default_price = mrp;
                }
                variants.push(json!({
                    "id": vid,
                    "unit": if unit.is_empty() { "Standard".to_string() } else { unit },
                    "batch_id": batch_id,
                    "batch_no": batch_no,
                    "mrp": mrp,
                    "price": mrp,
                    "exp_date": exp_date,
                }));
            }
            json!({
                "id": id,
                "name": name,
                "category": category,
                "variant_id": default_variant_id,
                "batch_id": default_batch_id,
                "price": default_price,
                "variants": variants,
            })
        })
        .collect();

    let invoices = s.db.list_invoices().unwrap_or_default();
    let mut items_map = s.db.list_all_invoice_items_map().unwrap_or_default();
    let mut recent_items = Vec::new();
    let mut seen_products = std::collections::HashSet::new();
    for inv in invoices.iter().filter(|i| i.customer_id == contact.id) {
        if let Some(items) = items_map.remove(&inv.id) {
            for it in items {
                let pid = it.get("product_id").and_then(|v| v.as_i64()).unwrap_or(0);
                if pid > 0 && seen_products.insert(pid) {
                    recent_items.push(json!({
                        "product_id": pid,
                        "product_name": it.get("product_name").and_then(|v| v.as_str()).unwrap_or("Item"),
                        "qty": it.get("qty").and_then(|v| v.as_f64()).unwrap_or(1.0),
                        "rate": it.get("rate").and_then(|v| v.as_f64()).unwrap_or(0.0),
                    }));
                }
            }
        }
    }

    (
        StatusCode::OK,
        Json(ApiEnvelope::ok(json!({
            "customer_name": contact.name,
            "catalog": catalog,
            "recent_items": recent_items,
            "items": recent_items,
        }))),
    )
        .into_response()
}

async fn public_get_invoice_pdf(
    State(s): State<AppState>,
    Path((_token, invoice_id)): Path<(String, i64)>,
) -> Response {
    let payload = serde_json::json!({ "invoice_id": invoice_id });
    let req: crate::routes::documents::InvoicePreviewRequest =
        match serde_json::from_value(payload) {
            Ok(r) => r,
            Err(e) => return bad_req(&e.to_string()),
        };
    crate::routes::documents::preview_invoice_pdf(State(s), Json(req)).await
}

async fn public_get_payment_pdf(
    State(s): State<AppState>,
    Path((_token, payment_id)): Path<(String, i64)>,
) -> Response {
    let payload = serde_json::json!({ "payment_id": payment_id });
    let req: crate::routes::documents::PaymentPreviewRequest =
        match serde_json::from_value(payload) {
            Ok(r) => r,
            Err(e) => return bad_req(&e.to_string()),
        };
    crate::routes::documents::preview_payment_pdf(State(s), Json(req)).await
}

async fn public_get_merged_pdf(
    State(s): State<AppState>,
    Path(_token): Path<String>,
    Json(payload): Json<serde_json::Value>,
) -> Response {
    let invoice_ids: Vec<i64> = payload
        .get("invoice_ids")
        .and_then(|v| v.as_array())
        .map(|arr| arr.iter().filter_map(|v| v.as_i64()).collect())
        .unwrap_or_default();
    let payment_ids: Vec<i64> = payload
        .get("payment_ids")
        .and_then(|v| v.as_array())
        .map(|arr| arr.iter().filter_map(|v| v.as_i64()).collect())
        .unwrap_or_default();

    let mut docs = Vec::new();
    for id in invoice_ids {
        if let Ok(bytes) = crate::routes::documents::render_invoice_pdf_bytes(&s, id) {
            docs.push(bytes);
        }
    }
    for id in payment_ids {
        if let Ok(bytes) = crate::routes::documents::render_payment_pdf_bytes(&s, id) {
            docs.push(bytes);
        }
    }

    if docs.is_empty() {
        return bad_req("No valid documents found for the selected IDs");
    }

    match crate::routes::documents::merge_pdfs(docs) {
        Ok(pdf) => (
            StatusCode::OK,
            [
                (axum::http::header::CONTENT_TYPE, "application/pdf"),
                (axum::http::header::CACHE_CONTROL, "no-store"),
                (axum::http::header::CONTENT_DISPOSITION, "inline"),
            ],
            pdf,
        )
            .into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "ok": false, "error": e })),
        )
            .into_response(),
    }
}

async fn public_submit_order(
    State(s): State<AppState>,
    Json(payload): Json<serde_json::Value>,
) -> Response {
    let token = payload
        .get("token")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .unwrap_or("");
    if token.is_empty() {
        return bad_req("Customer token is required");
    }
    let contacts = match s.db.list_contacts() {
        Ok(c) => c,
        Err(e) => return db_err(e),
    };
    let Some(contact) = contacts.into_iter().find(|c| {
        c.ledger_token
            .as_deref()
            .map(|t| t.eq_ignore_ascii_case(token))
            .unwrap_or(false)
            || token.parse::<i64>().ok() == Some(c.id)
    }) else {
        return (
            StatusCode::NOT_FOUND,
            Json(json!({ "ok": false, "error": DomainError::not_found("Customer") })),
        )
            .into_response();
    };

    let items = payload
        .get("items")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    if items.is_empty() {
        return bad_req("At least one item is required");
    }

    let mut total_amount = 0.0;
    let mut item_lines = Vec::new();
    for it in &items {
        let name = it
            .get("product_name")
            .and_then(|v| v.as_str())
            .unwrap_or("Item");
        let unit = it.get("unit").and_then(|v| v.as_str()).unwrap_or("");
        let price = it.get("price").and_then(|v| v.as_f64()).unwrap_or(0.0);
        let qty = it.get("quantity").and_then(|v| v.as_f64()).unwrap_or(0.0);
        total_amount += price * qty;
        item_lines.push(format!("{name} ({unit}) x {qty}"));
    }

    let next_num = s.db.list_orders().map(|o| o.len() + 1).unwrap_or(1);
    let order_number = format!("ORD-WEB-{next_num:04}");
    let user_notes = payload.get("notes").and_then(|v| v.as_str()).unwrap_or("");
    let order_notes = if user_notes.trim().is_empty() {
        format!("Portal order: {}", item_lines.join(", "))
    } else {
        format!("{} | Items: {}", user_notes.trim(), item_lines.join(", "))
    };

    match s
        .db
        .create_order(contact.id, &order_number, "pending", total_amount, Some(&order_notes))
    {
        Ok(_) => (
            StatusCode::CREATED,
            Json(json!({
                "ok": true,
                "success": true,
                "order_number": order_number,
                "total_amount": total_amount,
                "message": "Order submitted successfully"
            })),
        )
            .into_response(),
        Err(e) => db_err(e),
    }
}

async fn public_get_payment_link(
    State(s): State<AppState>,
    Path(code): Path<String>,
) -> Response {
    let trimmed = code.trim();
    if trimmed.is_empty() {
        return bad_req("Payment link code is required");
    }
    let settings_map: std::collections::HashMap<String, String> = s
        .db
        .list_settings()
        .unwrap_or_default()
        .into_iter()
        .map(|row| (row.setting_key, row.setting_value))
        .collect();
    let company_name = settings_map
        .get("company_name")
        .filter(|v| !v.trim().is_empty())
        .or_else(|| settings_map.get("company_legal_name").filter(|v| !v.trim().is_empty()))
        .cloned()
        .unwrap_or_else(|| "Utkal Chemical Aushadhalaya".to_string());
    let bank_details = json!({
        "company_name": company_name,
        "account_holder": settings_map.get("bank_account_holder").cloned().unwrap_or_default(),
        "account_number": settings_map.get("bank_account_number").cloned().unwrap_or_default(),
        "ifsc": settings_map.get("bank_ifsc").cloned().unwrap_or_default(),
        "branch": settings_map.get("bank_branch").cloned().unwrap_or_default(),
        "upi_id": settings_map.get("payment_upi_id")
            .filter(|v| !v.trim().is_empty())
            .or_else(|| settings_map.get("bank_upi_id").filter(|v| !v.trim().is_empty()))
            .or_else(|| settings_map.get("upi_id").filter(|v| !v.trim().is_empty()))
            .cloned()
            .unwrap_or_default(),
        "account_type": settings_map.get("bank_account_type").cloned().unwrap_or_default(),
        "mmid": settings_map.get("bank_mmid").cloned().unwrap_or_default(),
        "show_mmid": settings_map.get("bank_show_mmid").cloned().unwrap_or_else(|| "true".to_string()),
    });

    let Ok(conn) = s.db.lock() else {
        return db_err(DomainError::validation("Database lock error"));
    };
    let row: Result<Option<(String, String, f64, Option<String>, Option<String>, Option<String>, Option<f64>, Option<String>, Option<String>, i64)>, _> = conn
        .query_row(
            "SELECT pl.link_code, COALESCE(pl.status, 'ACTIVE'), COALESCE(pl.amount, 0),
                    pl.description, pl.claimed_utr, pl.payer_name, pl.claimed_amount,
                    pl.claimed_notes, pl.claimed_at, pl.customer_id
             FROM payment_links pl
             WHERE UPPER(pl.link_code) = UPPER(?1)",
            rusqlite::params![trimmed],
            |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                    r.get(6)?,
                    r.get(7)?,
                    r.get(8)?,
                    r.get(9)?,
                ))
            },
        )
        .ok()
        .map(Some)
        .ok_or(());
    drop(conn);

    let Some(Some((link_code, status, amount, description, claimed_utr, payer_name, claimed_amount, claimed_notes, claimed_at, customer_id))) = row.ok() else {
        return (
            StatusCode::NOT_FOUND,
            Json(json!({ "ok": false, "error": "Payment link not found or expired" })),
        )
            .into_response();
    };

    let customer = s
        .db
        .list_contacts()
        .unwrap_or_default()
        .into_iter()
        .find(|c| c.id == customer_id);

    let confirmation = claimed_utr.map(|utr| {
        json!({
            "utr": utr,
            "amount_claimed": claimed_amount.unwrap_or(amount),
            "payer_name": payer_name.unwrap_or_default(),
            "notes": claimed_notes,
            "submitted_at": claimed_at.unwrap_or_default(),
        })
    });

    (
        StatusCode::OK,
        Json(json!({
            "code": link_code,
            "status": status,
            "amount": amount,
            "customer_name": customer.as_ref().map(|c| c.name.as_str()).unwrap_or("Customer"),
            "customer_token": customer.as_ref().and_then(|c| c.ledger_token.as_deref()),
            "company_name": company_name,
            "description": description.unwrap_or_default(),
            "invoices": [],
            "is_split": false,
            "tranches": [],
            "bank_details": bank_details,
            "confirmation": confirmation,
        })),
    )
        .into_response()
}

async fn public_confirm_payment_link(
    State(s): State<AppState>,
    Path(code): Path<String>,
    Json(payload): Json<serde_json::Value>,
) -> Response {
    let utr = payload
        .get("utr")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .unwrap_or("");
    let amount = payload.get("amount").and_then(|v| v.as_f64()).unwrap_or(0.0);
    let payer_name = payload
        .get("payer_name")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let notes = payload.get("notes").and_then(|v| v.as_str()).unwrap_or("");

    let Ok(conn) = s.db.lock() else {
        return db_err(DomainError::validation("Database lock error"));
    };
    let updated = conn.execute(
        "UPDATE payment_links
         SET status = 'CLAIMED', claimed_utr = ?1, claimed_amount = ?2,
             payer_name = ?3, claimed_notes = ?4, claimed_at = CURRENT_TIMESTAMP,
             updated_at = CURRENT_TIMESTAMP
         WHERE UPPER(link_code) = UPPER(?5)",
        rusqlite::params![utr, amount, payer_name, notes, code.trim()],
    );
    match updated {
        Ok(n) if n > 0 => (
            StatusCode::OK,
            Json(json!({
                "ok": true,
                "success": true,
                "status": "CLAIMED",
                "code": code.trim(),
                "message": "Payment confirmation submitted for verification"
            })),
        )
            .into_response(),
        Ok(_) => (
            StatusCode::NOT_FOUND,
            Json(json!({ "ok": false, "error": "Payment link not found" })),
        )
            .into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "ok": false, "error": e.to_string() })),
        )
            .into_response(),
    }
}

async fn public_get_payment_receipt_pdf(
    State(s): State<AppState>,
    Path(code): Path<String>,
) -> Response {
    use erp_documents::core_documents::pdf::{
        render_payment_voucher_pdf, PaymentVoucherRenderData, VoucherType,
    };
    let data = PaymentVoucherRenderData {
        voucher_type: VoucherType::ProvisionalReceipt,
        reference_number: code.trim().to_string(),
        payment_date: String::new(),
        customer_name: "Customer".to_string(),
        customer_gstin: String::new(),
        customer_licence_no: String::new(),
        customer_pan: String::new(),
        customer_phone: String::new(),
        customer_address: String::new(),
        amount: 0.0,
        payment_method: "UPI".to_string(),
        linked_invoice_no: None,
        linked_invoice_amount: None,
        current_outstanding_due: None,
        account_status: None,
        aging_days: None,
        due_percentage: None,
        settlement_percentage: None,
        total_billed_amount: None,
        total_settled_amount: None,
        overdue_since_date: None,
        export_mode: false,
        due_bills: vec![],
        remarks: Some("Provisional payment link receipt".to_string()),
        customer_ledger_token: None,
        customer_id: None,
        app_settings: s
            .db
            .list_settings()
            .unwrap_or_default()
            .into_iter()
            .map(|r| (r.setting_key, r.setting_value))
            .collect(),
    };
    match render_payment_voucher_pdf(&data) {
        Ok(pdf) => (
            StatusCode::OK,
            [
                (axum::http::header::CONTENT_TYPE, "application/pdf"),
                (axum::http::header::CACHE_CONTROL, "no-store"),
                (axum::http::header::CONTENT_DISPOSITION, "inline"),
            ],
            pdf,
        )
            .into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "ok": false, "error": e })),
        )
            .into_response(),
    }
}

fn hmac_sha256_hex(secret: &[u8], message: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    const BLOCK_SIZE: usize = 64;
    let mut key = [0u8; BLOCK_SIZE];
    if secret.len() > BLOCK_SIZE {
        let hashed = Sha256::digest(secret);
        key[..hashed.len()].copy_from_slice(&hashed);
    } else {
        key[..secret.len()].copy_from_slice(secret);
    }
    let mut ipad = [0x36u8; BLOCK_SIZE];
    let mut opad = [0x5cu8; BLOCK_SIZE];
    for i in 0..BLOCK_SIZE {
        ipad[i] ^= key[i];
        opad[i] ^= key[i];
    }
    let mut inner = Sha256::new();
    inner.update(ipad);
    inner.update(message);
    let inner_hash = inner.finalize();

    let mut outer = Sha256::new();
    outer.update(opad);
    outer.update(inner_hash);
    let mac = outer.finalize();
    mac.iter().map(|b| format!("{b:02x}")).collect()
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

fn razorpay_keys() -> Option<(String, String)> {
    let key_id = std::env::var("RAZORPAY_KEY_ID")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())?;
    let key_secret = std::env::var("RAZORPAY_KEY_SECRET")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())?;
    Some((key_id, key_secret))
}

async fn public_razorpay_create_order(Json(payload): Json<serde_json::Value>) -> Response {
    let Some((key_id, key_secret)) = razorpay_keys() else {
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(json!({
                "ok": false,
                "error": "Online card and net-banking checkout is temporarily unavailable. Please use UPI or Bank Transfer to complete your payment."
            })),
        )
            .into_response();
    };

    let amount = payload.get("amount").and_then(|v| v.as_u64()).unwrap_or(0);
    if amount < 100 {
        return bad_req("Minimum payment amount is 100 paise (INR 1.00)");
    }
    let currency = payload
        .get("currency")
        .and_then(|v| v.as_str())
        .unwrap_or("INR");
    let receipt = payload
        .get("receipt")
        .and_then(|v| v.as_str())
        .unwrap_or("uca_portal");
    let notes = payload.get("notes").cloned().unwrap_or_else(|| json!({}));

    let client = match reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(15))
        .build()
    {
        Ok(c) => c,
        Err(e) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "ok": false, "error": e.to_string() })),
            )
                .into_response();
        }
    };

    let resp = client
        .post("https://api.razorpay.com/v1/orders")
        .basic_auth(&key_id, Some(&key_secret))
        .json(&json!({
            "amount": amount,
            "currency": currency,
            "receipt": receipt,
            "notes": notes,
        }))
        .send()
        .await;

    match resp {
        Ok(r) => {
            let status = r.status();
            let body: serde_json::Value = r.json().await.unwrap_or_else(|_| json!({}));
            if status.is_success() {
                (
                    StatusCode::OK,
                    Json(json!({
                        "order_id": body.get("id").and_then(|v| v.as_str()).unwrap_or(""),
                        "amount": body.get("amount").and_then(|v| v.as_u64()).unwrap_or(amount),
                        "currency": body.get("currency").and_then(|v| v.as_str()).unwrap_or(currency),
                        "receipt": body.get("receipt").and_then(|v| v.as_str()).unwrap_or(receipt),
                        "key_id": key_id,
                    })),
                )
                    .into_response()
            } else {
                let msg = body
                    .pointer("/error/description")
                    .and_then(|v| v.as_str())
                    .unwrap_or("Unable to create payment order");
                (
                    StatusCode::BAD_GATEWAY,
                    Json(json!({ "ok": false, "error": msg })),
                )
                    .into_response()
            }
        }
        Err(_) => (
            StatusCode::BAD_GATEWAY,
            Json(json!({
                "ok": false,
                "error": "Unable to reach online payment gateway right now. Please try UPI or Bank Transfer."
            })),
        )
            .into_response(),
    }
}

async fn public_razorpay_verify(
    State(s): State<AppState>,
    Json(payload): Json<serde_json::Value>,
) -> Response {
    let Some((_key_id, key_secret)) = razorpay_keys() else {
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(json!({
                "ok": false,
                "error": "Online card and net-banking checkout is temporarily unavailable. Please use UPI or Bank Transfer to complete your payment."
            })),
        )
            .into_response();
    };

    let order_id = payload
        .get("razorpay_order_id")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .unwrap_or("");
    let payment_id = payload
        .get("razorpay_payment_id")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .unwrap_or("");
    let signature = payload
        .get("razorpay_signature")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .unwrap_or("");

    if order_id.is_empty() || payment_id.is_empty() || signature.is_empty() {
        return bad_req("Missing payment verification fields");
    }

    let expected = hmac_sha256_hex(
        key_secret.as_bytes(),
        format!("{order_id}|{payment_id}").as_bytes(),
    );
    if !constant_time_eq(expected.as_bytes(), signature.to_ascii_lowercase().as_bytes()) {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "ok": false, "error": "Payment signature verification failed." })),
        )
            .into_response();
    }

    let link_code = payload
        .get("link_code")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .unwrap_or("");
    let amount_inr = payload
        .get("amount_inr")
        .and_then(|v| v.as_f64())
        .unwrap_or(0.0);
    let payer_name = payload
        .get("payer_name")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let invoice_no = payload
        .get("invoice_no")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let customer_token = payload
        .get("customer_token")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .unwrap_or("");
    let explicit_customer_id = payload.get("customer_id").and_then(|v| v.as_i64());

    // Resolve customer_id from payment link, explicit customer_id, or ledger_token
    let mut resolved_customer_id: Option<i64> = explicit_customer_id;
    if !link_code.is_empty() {
        if let Ok(conn) = s.db.lock() {
            if let Ok(cid) = conn.query_row(
                "SELECT customer_id FROM payment_links WHERE UPPER(link_code) = UPPER(?1)",
                rusqlite::params![link_code],
                |r| r.get::<_, i64>(0),
            ) {
                resolved_customer_id = Some(cid);
            }
            let _ = conn.execute(
                "UPDATE payment_links
                 SET status = 'PAID', claimed_utr = ?1, claimed_amount = ?2,
                     payer_name = ?3, claimed_notes = 'Verified via Razorpay',
                     claimed_at = CURRENT_TIMESTAMP, updated_at = CURRENT_TIMESTAMP
                 WHERE UPPER(link_code) = UPPER(?4)",
                rusqlite::params![payment_id, amount_inr, payer_name, link_code],
            );
        }
    }
    if resolved_customer_id.is_none() && !customer_token.is_empty() {
        resolved_customer_id = s
            .db
            .list_contacts()
            .unwrap_or_default()
            .into_iter()
            .find(|c| {
                c.ledger_token
                    .as_deref()
                    .map(|t| t.eq_ignore_ascii_case(customer_token))
                    .unwrap_or(false)
                    || customer_token.parse::<i64>().ok() == Some(c.id)
            })
            .map(|c| c.id);
    }

    // Auto-credit ERP payments table (guarded against duplicate payment_id)
    let mut credited_payment_id: Option<i64> = None;
    let mut already_credited = false;
    if let Some(cid) = resolved_customer_id {
        if amount_inr > 0.0 {
            let existing = s
                .db
                .list_payments()
                .unwrap_or_default()
                .into_iter()
                .find(|p| p.reference_number.as_deref() == Some(payment_id));
            if let Some(prev) = existing {
                already_credited = true;
                credited_payment_id = Some(prev.id);
            } else {
                let invoice_id = invoice_no.and_then(|no| {
                    s.db.list_invoices()
                        .unwrap_or_default()
                        .into_iter()
                        .find(|inv| inv.customer_id == cid && inv.invoice_no.eq_ignore_ascii_case(no))
                        .map(|inv| inv.id)
                });
                let note_text = match invoice_no {
                    Some(no) => format!("Auto-credited via Razorpay (order {order_id}, invoice {no})"),
                    None => format!("Auto-credited via Razorpay (order {order_id})"),
                };
                let today = {
                    let secs = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map(|d| d.as_secs() as i64)
                        .unwrap_or(0);
                    let days = secs.div_euclid(86_400);
                    let z = days + 719_468;
                    let era = z.div_euclid(146_097);
                    let doe = z - era * 146_097;
                    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
                    let y = yoe + era * 400;
                    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
                    let mp = (5 * doy + 2) / 153;
                    let d = doy - (153 * mp + 2) / 5 + 1;
                    let m = if mp < 10 { mp + 3 } else { mp - 9 };
                    let yr = if m <= 2 { y + 1 } else { y };
                    format!("{yr:04}-{m:02}-{d:02}")
                };
                let p_input = erp_billing::PaymentInput {
                    customer_id: cid,
                    payment_type: Some("PAYMENT".to_string()),
                    amount: amount_inr,
                    credit_amount: 0.0,
                    reason: Some("Online payment via Razorpay".to_string()),
                    payment_medium: Some("Razorpay".to_string()),
                    reference_number: Some(payment_id.to_string()),
                    payment_date: Some(today),
                    invoice_id,
                    notes: Some(note_text),
                };
                if let Ok(rec) = s.db.create_payment(&p_input) {
                    credited_payment_id = Some(rec.id);
                    if !link_code.is_empty() {
                        if let Ok(conn) = s.db.lock() {
                            let _ = conn.execute(
                                "UPDATE payment_links SET settled_payment_id = ?1 WHERE UPPER(link_code) = UPPER(?2)",
                                rusqlite::params![rec.id, link_code],
                            );
                        }
                    }
                }
            }
        }
    }

    (
        StatusCode::OK,
        Json(json!({
            "success": true,
            "verified": true,
            "order_id": order_id,
            "payment_id": payment_id,
            "auto_credited": credited_payment_id.is_some(),
            "already_credited": already_credited,
            "credited_payment_id": credited_payment_id,
            "confirmation": {
                "utr": payment_id,
                "amount_claimed": amount_inr,
                "payer_name": payer_name,
                "submitted_at": "verified",
            }
        })),
    )
        .into_response()
}
