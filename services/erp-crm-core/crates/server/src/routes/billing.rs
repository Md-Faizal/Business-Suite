//! `/api/v1/invoices` and `/api/v1/payments` REST handlers.

use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use erp_billing::{validate_invoice, validate_payment, InvoiceInput, PaymentInput};
use erp_shared_kernel::{ApiEnvelope, DomainError, DomainEvent};
use serde::Deserialize;
use serde_json::json;

use crate::AppState;

#[derive(Deserialize, Default)]
struct LedgerPdfQuery {
    #[serde(rename = "customerId")]
    customer_id: Option<String>,
    #[serde(rename = "customerName")]
    customer_name: Option<String>,
    #[serde(rename = "timeFilter")]
    time_filter: Option<String>,
    mode: Option<String>,
}

#[derive(Deserialize)]
struct InvoiceCreateItem {
    #[serde(default)]
    product_id: Option<i64>,
    #[serde(default)]
    variant_id: Option<i64>,
    #[serde(default)]
    batch_id: Option<i64>,
    #[serde(default)]
    qty: f64,
    #[serde(default)]
    quantity: f64,
    #[serde(default)]
    rate: f64,
    #[serde(default)]
    gst_percent: f64,
    #[serde(default)]
    final_amount: Option<f64>,
}

#[derive(Deserialize)]
struct InvoiceCreateInput {
    #[serde(default)]
    customer_id: Option<i64>,
    #[serde(default)]
    customer_name: Option<String>,
    #[serde(default)]
    invoice_no: Option<String>,
    #[serde(default)]
    invoice_date: Option<String>,
    #[serde(default)]
    due_date: Option<String>,
    #[serde(default)]
    total_amount: f64,
    #[serde(default)]
    subtotal: f64,
    #[serde(default)]
    total_discount: f64,
    #[serde(default)]
    total_gst: f64,
    #[serde(default)]
    round_off: f64,
    #[serde(default)]
    grand_total: f64,
    #[serde(default)]
    previous_due: f64,
    #[serde(default)]
    notes: Option<String>,
    #[serde(default)]
    products: Vec<InvoiceCreateItem>,
    #[serde(default)]
    items: Vec<InvoiceCreateItem>,
}

pub fn invoices_router() -> Router<AppState> {
    Router::new()
        .route("/", get(list_invoices).post(create_invoice))
        .route("/summary", get(invoice_summary))
        .route("/ledger/recalculate", axum::routing::post(recalculate_ledger))
        .route("/customers/outstanding", get(outstanding_customers))
        .route("/creditnotes", get(list_credit_notes).post(create_credit_note))
        .route(
            "/creditnotes/:id",
            axum::routing::put(update_payment).delete(delete_payment),
        )
        .route("/:id/item-count", get(invoice_item_count))
        .route("/:id/status", axum::routing::put(update_invoice_status))
        .route("/:id", get(get_invoice).put(update_invoice).delete(delete_invoice))
}

pub fn payments_router() -> Router<AppState> {
    Router::new()
        .route("/", get(list_payments).post(create_payment))
        .route("/summary", get(payment_summary))
        .route("/total-collected", get(total_collected))
        .route("/next-reference", get(next_payment_reference))
        .route("/next-credit-reference", get(next_credit_reference))
        .route("/:id", get(get_payment).put(update_payment).delete(delete_payment))
}

pub fn billing_ledger_router() -> Router<AppState> {
    Router::new()
        .route("/ledger/customers", get(ledger_customers))
        .route("/ledger/export-pdf", get(export_ledger_pdf))
        .route("/ledger/recalculate", axum::routing::post(recalculate_ledger))
        .route("/payment-links", get(list_payment_links).post(create_payment_link))
        .route(
            "/payment-links/:id",
            axum::routing::put(update_payment_link).delete(delete_payment_link),
        )
        .route(
            "/payment-links/:id/settle",
            axum::routing::post(settle_payment_link),
        )
        .route("/preference", axum::routing::post(save_customer_preference))
        .route(
            "/preference/:customer/:product",
            get(get_customer_preference),
        )
        .route(
            "/customer-items/:customer",
            get(get_customer_billed_items),
        )
}

async fn next_payment_reference(State(state): State<AppState>) -> Response {
    let next = state.db.list_payments().map(|p| p.len() + 1).unwrap_or(1);
    let reference = format!("PAY-{next:04}");
    (
        StatusCode::OK,
        Json(ApiEnvelope::ok(json!({ "reference": reference, "nextReference": reference }))),
    )
        .into_response()
}

async fn next_credit_reference(State(state): State<AppState>) -> Response {
    let next = state.db.list_payments().map(|p| p.len() + 1).unwrap_or(1);
    let reference = format!("CN-{next:04}");
    (
        StatusCode::OK,
        Json(ApiEnvelope::ok(json!({ "reference": reference, "nextReference": reference }))),
    )
        .into_response()
}

async fn list_credit_notes(State(state): State<AppState>) -> Response {
    match state.db.list_payments() {
        Ok(items) => {
            let notes: Vec<_> = items
                .into_iter()
                .filter(|p| p.payment_type.eq_ignore_ascii_case("CREDIT_NOTE"))
                .collect();
            (StatusCode::OK, Json(ApiEnvelope::ok(notes))).into_response()
        }
        Err(err) => db_error(err),
    }
}

async fn outstanding_customers(State(state): State<AppState>) -> Response {
    let contacts = match state.db.list_contacts() {
        Ok(c) => c,
        Err(err) => return db_error(err),
    };
    let invoices = state.db.list_invoices().unwrap_or_default();
    let payments = state.db.list_payments().unwrap_or_default();

    let rows: Vec<serde_json::Value> = contacts
        .into_iter()
        .filter_map(|c| {
            let total_bills: f64 = invoices
                .iter()
                .filter(|inv| inv.customer_id == c.id)
                .map(|inv| inv.grand_total)
                .sum();
            let total_payments: f64 = payments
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
            let balance = c.opening_balance + total_bills - total_payments;
            if balance > 0.01 {
                Some(json!({
                    "id": c.id,
                    "name": c.name,
                    "email": c.email,
                    "phone": c.phone,
                    "opening_balance": c.opening_balance,
                    "total_bills": total_bills,
                    "total_payments": total_payments,
                    "balance_due": balance,
                    "outstanding": balance,
                }))
            } else {
                None
            }
        })
        .collect();

    (StatusCode::OK, Json(ApiEnvelope::ok(rows))).into_response()
}

async fn list_payment_links(State(state): State<AppState>) -> Response {
    let Ok(conn) = state.db.lock() else {
        return db_error(DomainError::validation("Database lock error"));
    };
    let mut rows_out: Vec<serde_json::Value> = Vec::new();
    if let Ok(mut stmt) = conn.prepare(
        "SELECT pl.id, pl.link_code, pl.customer_id, COALESCE(c.name, 'Customer'), c.phone,
                COALESCE(pl.amount, 0), pl.description, COALESCE(pl.status, 'ACTIVE'),
                pl.claimed_utr, pl.claimed_amount, pl.claimed_notes, pl.payer_name, pl.claimed_at, pl.created_at
         FROM payment_links pl
         LEFT JOIN contacts c ON c.id = pl.customer_id
         ORDER BY pl.id DESC",
    ) {
        if let Ok(rows) = stmt.query_map([], |r| {
            Ok(json!({
                "id": r.get::<_, i64>(0)?,
                "link_code": r.get::<_, String>(1)?,
                "customer_id": r.get::<_, i64>(2)?,
                "customer_name": r.get::<_, String>(3)?,
                "customer_phone": r.get::<_, Option<String>>(4)?,
                "amount": r.get::<_, f64>(5)?,
                "description": r.get::<_, Option<String>>(6)?,
                "status": r.get::<_, String>(7)?,
                "claimed_utr": r.get::<_, Option<String>>(8)?,
                "claimed_amount": r.get::<_, Option<f64>>(9)?,
                "claimed_notes": r.get::<_, Option<String>>(10)?,
                "payer_name": r.get::<_, Option<String>>(11)?,
                "claimed_at": r.get::<_, Option<String>>(12)?,
                "created_at": r.get::<_, Option<String>>(13)?,
            }))
        }) {
            rows_out = rows.flatten().collect();
        }
    }
    (StatusCode::OK, Json(ApiEnvelope::ok(rows_out))).into_response()
}

async fn get_customer_preference(
    State(state): State<AppState>,
    Path((customer, product)): Path<(String, String)>,
) -> Response {
    let pref = state.db.lock().ok().and_then(|conn| {
        conn.query_row(
            "SELECT preference_json FROM customer_product_preferences
             WHERE LOWER(customer_name) = LOWER(?1) AND LOWER(product_name) = LOWER(?2)",
            rusqlite::params![customer.trim(), product.trim()],
            |r| r.get::<_, String>(0),
        )
        .ok()
        .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
    });
    (
        StatusCode::OK,
        Json(json!({ "ok": true, "success": true, "status": "success", "data": pref })),
    )
        .into_response()
}

async fn save_customer_preference(
    State(state): State<AppState>,
    Json(payload): Json<serde_json::Value>,
) -> Response {
    let customer = payload
        .get("customer_name")
        .or_else(|| payload.get("customerName"))
        .or_else(|| payload.get("customer"))
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_string())
        .unwrap_or_default();
    let product = payload
        .get("product_name")
        .or_else(|| payload.get("productName"))
        .or_else(|| payload.get("product"))
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_string())
        .unwrap_or_default();
    if customer.is_empty() || product.is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "ok": false, "error": DomainError::validation("customer_name and product_name are required") })),
        )
            .into_response();
    }
    let pref_json = serde_json::to_string(&payload).unwrap_or_else(|_| "{}".to_string());
    if let Ok(conn) = state.db.lock() {
        let _ = conn.execute(
            "INSERT INTO customer_product_preferences (customer_name, product_name, preference_json, updated_at)
             VALUES (?1, ?2, ?3, CURRENT_TIMESTAMP)
             ON CONFLICT(customer_name, product_name) DO UPDATE SET
               preference_json = excluded.preference_json,
               updated_at = CURRENT_TIMESTAMP",
            rusqlite::params![customer, product, pref_json],
        );
    }
    (
        StatusCode::OK,
        Json(ApiEnvelope::ok(payload)),
    )
        .into_response()
}

async fn get_customer_billed_items(
    State(state): State<AppState>,
    Path(customer): Path<String>,
) -> Response {
    let trimmed = customer.trim();
    let contacts = state.db.list_contacts().unwrap_or_default();
    let contact = contacts.into_iter().find(|c| {
        c.name.eq_ignore_ascii_case(trimmed) || trimmed.parse::<i64>().ok() == Some(c.id)
    });
    let Some(c) = contact else {
        return (StatusCode::OK, Json(ApiEnvelope::ok(json!([])))).into_response();
    };
    let invoices = state.db.list_invoices().unwrap_or_default();
    let mut items_out: Vec<serde_json::Value> = Vec::new();
    for inv in invoices.into_iter().filter(|i| i.customer_id == c.id) {
        let inv_items = state.db.list_invoice_items(inv.id).unwrap_or_default();
        for mut it in inv_items {
            if let Some(obj) = it.as_object_mut() {
                obj.insert("invoice_id".to_string(), json!(inv.id));
                obj.insert("invoice_no".to_string(), json!(inv.invoice_no));
                obj.insert("invoice_date".to_string(), json!(inv.invoice_date));
            }
            items_out.push(it);
        }
    }
    (StatusCode::OK, Json(ApiEnvelope::ok(items_out))).into_response()
}

async fn create_payment_link(
    State(state): State<AppState>,
    Json(payload): Json<serde_json::Value>,
) -> Response {
    let customer_id = payload
        .get("customer_id")
        .or_else(|| payload.get("customerId"))
        .and_then(|v| v.as_i64().or_else(|| v.as_str().and_then(|s| s.parse::<i64>().ok())))
        .unwrap_or(0);
    let amount = payload
        .get("amount")
        .and_then(|v| v.as_f64().or_else(|| v.as_str().and_then(|s| s.parse::<f64>().ok())))
        .unwrap_or(0.0);
    let description = payload
        .get("description")
        .and_then(|v| v.as_str())
        .unwrap_or("Payment Request")
        .to_string();
    let link_code = payload
        .get("link_code")
        .and_then(|v| v.as_str())
        .filter(|s| !s.trim().is_empty())
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|| {
            let ms = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis())
                .unwrap_or(0);
            format!("PL{:X}", ms & 0xFFFF_FFFF)
        });
    if customer_id <= 0 || amount <= 0.0 {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "ok": false, "error": DomainError::validation("Valid customer_id and amount > 0 are required") })),
        )
            .into_response();
    }
    let Ok(conn) = state.db.lock() else {
        return db_error(DomainError::validation("Database lock error"));
    };
    match conn.execute(
        "INSERT INTO payment_links (link_code, customer_id, amount, description, status)
         VALUES (?1, ?2, ?3, ?4, 'ACTIVE')",
        rusqlite::params![link_code, customer_id, amount, description],
    ) {
        Ok(_) => {
            let id = conn.last_insert_rowid();
            (
                StatusCode::CREATED,
                Json(ApiEnvelope::ok(json!({
                    "id": id,
                    "link_code": link_code,
                    "customer_id": customer_id,
                    "amount": amount,
                    "description": description,
                    "status": "ACTIVE",
                }))),
            )
                .into_response()
        }
        Err(e) => db_error(DomainError::validation(e.to_string())),
    }
}

async fn update_payment_link(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(payload): Json<serde_json::Value>,
) -> Response {
    let Ok(conn) = state.db.lock() else {
        return db_error(DomainError::validation("Database lock error"));
    };
    if let Some(status) = payload.get("status").and_then(|v| v.as_str()) {
        let _ = conn.execute(
            "UPDATE payment_links SET status = ?1 WHERE id = ?2",
            rusqlite::params![status, id],
        );
    }
    if let Some(amt) = payload
        .get("amount")
        .and_then(|v| v.as_f64().or_else(|| v.as_str().and_then(|s| s.parse::<f64>().ok())))
    {
        let _ = conn.execute(
            "UPDATE payment_links SET amount = ?1 WHERE id = ?2",
            rusqlite::params![amt, id],
        );
    }
    if let Some(desc) = payload.get("description").and_then(|v| v.as_str()) {
        let _ = conn.execute(
            "UPDATE payment_links SET description = ?1 WHERE id = ?2",
            rusqlite::params![desc, id],
        );
    }
    if let Some(claimed_amt) = payload
        .get("claimed_amount")
        .and_then(|v| v.as_f64().or_else(|| v.as_str().and_then(|s| s.parse::<f64>().ok())))
    {
        let _ = conn.execute(
            "UPDATE payment_links SET claimed_amount = ?1 WHERE id = ?2",
            rusqlite::params![claimed_amt, id],
        );
    }
    if let Some(claimed_utr) = payload.get("claimed_utr").and_then(|v| v.as_str()) {
        let _ = conn.execute(
            "UPDATE payment_links SET claimed_utr = ?1 WHERE id = ?2",
            rusqlite::params![claimed_utr, id],
        );
    }
    if let Some(claimed_notes) = payload.get("claimed_notes").and_then(|v| v.as_str()) {
        let _ = conn.execute(
            "UPDATE payment_links SET claimed_notes = ?1 WHERE id = ?2",
            rusqlite::params![claimed_notes, id],
        );
    }
    (
        StatusCode::OK,
        Json(ApiEnvelope::ok(json!({ "id": id, "updated": true }))),
    )
        .into_response()
}

async fn delete_payment_link(State(state): State<AppState>, Path(id): Path<i64>) -> Response {
    let Ok(conn) = state.db.lock() else {
        return db_error(DomainError::validation("Database lock error"));
    };
    let deleted = conn
        .execute("DELETE FROM payment_links WHERE id = ?1", rusqlite::params![id])
        .unwrap_or(0);
    if deleted == 0 {
        return (
            StatusCode::NOT_FOUND,
            Json(json!({ "ok": false, "error": DomainError::not_found("Payment link") })),
        )
            .into_response();
    }
    (StatusCode::OK, Json(json!({ "ok": true, "deleted_id": id }))).into_response()
}

async fn settle_payment_link(State(state): State<AppState>, Path(id): Path<i64>) -> Response {
    let Ok(conn) = state.db.lock() else {
        return db_error(DomainError::validation("Database lock error"));
    };
    let updated = conn
        .execute(
            "UPDATE payment_links SET status = 'SETTLED', settled_at = CURRENT_TIMESTAMP WHERE id = ?1",
            rusqlite::params![id],
        )
        .unwrap_or(0);
    if updated == 0 {
        return (
            StatusCode::NOT_FOUND,
            Json(json!({ "ok": false, "error": DomainError::not_found("Payment link") })),
        )
            .into_response();
    }
    (
        StatusCode::OK,
        Json(ApiEnvelope::ok(json!({ "id": id, "status": "SETTLED" }))),
    )
        .into_response()
}

async fn recalculate_ledger(State(state): State<AppState>) -> Response {
    match state.db.recalculate_ledgers() {
        Ok(count) => (
            StatusCode::OK,
            Json(ApiEnvelope::ok(json!({
                "recalculated": true,
                "customers": count
            }))),
        )
            .into_response(),
        Err(err) => db_error(err),
    }
}

async fn total_collected(State(state): State<AppState>) -> Response {
    match state.db.list_payments() {
        Ok(items) => {
            let total: f64 = items.iter().map(|p| p.amount).sum();
            (
                StatusCode::OK,
                Json(ApiEnvelope::ok(json!({
                    "totalCollected": total,
                    "total_collected": total,
                    "count": items.len()
                }))),
            )
                .into_response()
        }
        Err(err) => db_error(err),
    }
}

async fn ledger_customers(State(state): State<AppState>) -> Response {
    let contacts = match state.db.list_contacts() {
        Ok(c) => c,
        Err(err) => return db_error(err),
    };
    let invoices = state.db.list_invoices().unwrap_or_default();
    let payments = state.db.list_payments().unwrap_or_default();

    let rows: Vec<serde_json::Value> = contacts
        .into_iter()
        .map(|c| {
            let cust_bills: Vec<serde_json::Value> = invoices
                .iter()
                .filter(|inv| inv.customer_id == c.id)
                .map(|inv| {
                    json!({
                        "id": inv.id,
                        "customer_id": inv.customer_id,
                        "invoice_no": inv.invoice_no,
                        "invoice_number": inv.invoice_no,
                        "total": inv.grand_total,
                        "grand_total": inv.grand_total,
                        "total_amount": inv.total_amount,
                        "total_discount": inv.total_discount,
                        "total_gst": inv.total_gst,
                        "round_off": inv.round_off,
                        "previous_due": inv.previous_due,
                        "date": inv.invoice_date,
                        "invoice_date": inv.invoice_date,
                        "due_date": inv.due_date,
                        "notes": inv.notes,
                    })
                })
                .collect();
            let cust_payments: Vec<serde_json::Value> = payments
                .iter()
                .filter(|p| p.customer_id == c.id)
                .map(|p| {
                    json!({
                        "id": p.id,
                        "customer_id": p.customer_id,
                        "invoice_id": p.invoice_id,
                        "amount": p.amount,
                        "credit_amount": p.credit_amount,
                        "type": p.payment_type,
                        "payment_type": p.payment_type,
                        "date": p.payment_date,
                        "payment_date": p.payment_date,
                        "payment_medium": p.payment_medium,
                        "mode": p.payment_medium,
                        "reference_number": p.reference_number,
                        "reference": p.reference_number,
                        "reason": p.reason,
                        "notes": p.notes,
                    })
                })
                .collect();
            let total_bills: f64 = invoices
                .iter()
                .filter(|inv| inv.customer_id == c.id)
                .map(|inv| inv.grand_total)
                .sum();
            let total_payments: f64 = payments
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
            let balance = c.opening_balance + total_bills - total_payments;
            let last_bill_date = invoices
                .iter()
                .filter(|inv| inv.customer_id == c.id)
                .filter_map(|inv| inv.invoice_date.clone())
                .max();
            let last_payment_date = payments
                .iter()
                .filter(|p| p.customer_id == c.id)
                .filter_map(|p| p.payment_date.clone())
                .max();
            let remaining_opening = (c.opening_balance - total_payments).max(0.0);
            let remaining_invoices = (balance - remaining_opening).max(0.0);
            let current_status = if balance > 0.01 {
                "OUTSTANDING"
            } else if balance < -0.01 {
                "CREDIT_BALANCE"
            } else {
                "SETTLED"
            };

            json!({
                "id": c.id,
                "customerId": c.id,
                "customer_id": c.id,
                "name": c.name,
                "customerName": c.name,
                "email": c.email,
                "phone": c.phone,
                "active": c.active,
                "is_active": c.active,
                "exclude_from_stats": c.exclude_from_stats,
                "opening_balance": c.opening_balance,
                "total_bills": total_bills,
                "total_debit": total_bills,
                "total_payments": total_payments,
                "total_credit": total_payments,
                "amountDue": balance,
                "balance_due": balance,
                "outstanding_balance": balance,
                "current_status": current_status,
                "remaining_opening": remaining_opening,
                "remaining_invoices": remaining_invoices,
                "bills_count": cust_bills.len(),
                "payments_count": cust_payments.len(),
                "last_bill_date": last_bill_date,
                "last_payment_date": last_payment_date,
                "bills": cust_bills,
                "payments": cust_payments,
            })
        })
        .collect();

    (StatusCode::OK, Json(ApiEnvelope::ok(rows))).into_response()
}

async fn export_ledger_pdf(
    State(state): State<AppState>,
    Query(query): Query<LedgerPdfQuery>,
) -> Response {
    use erp_documents::core_documents::pdf::{
        render_ledger_pdf, LedgerBillInput, LedgerCustomerInput, LedgerPaymentInput,
        LedgerPdfRequest,
    };
    use std::collections::HashMap;

    let contacts = match state.db.list_contacts() {
        Ok(contacts) => contacts,
        Err(err) => return db_error(err),
    };
    let invoices = state.db.list_invoices().unwrap_or_default();
    let payments = state.db.list_payments().unwrap_or_default();

    let mut filtered: Vec<_> = contacts
        .into_iter()
        .filter(|contact| {
            if let Some(customer_id) = query.customer_id.as_deref() {
                return customer_id == contact.id.to_string();
            }
            if let Some(customer_name) = query.customer_name.as_deref() {
                return contact.name.trim().eq_ignore_ascii_case(customer_name.trim());
            }
            true
        })
        .collect();
    if filtered.is_empty() && query.customer_id.is_some() {
        return (
            StatusCode::NOT_FOUND,
            Json(json!({ "ok": false, "error": DomainError::not_found("Customer") })),
        )
            .into_response();
    }

    let mut customers = Vec::new();
    for contact in filtered.drain(..) {
        let bills = invoices
            .iter()
            .filter(|invoice| invoice.customer_id == contact.id)
            .map(|invoice| LedgerBillInput {
                id: invoice.id.to_string(),
                invoice_no: invoice.invoice_no.clone(),
                date: invoice.invoice_date.clone().unwrap_or_else(|| invoice.created_at.clone()),
                due_date: invoice.due_date.clone(),
                amount: invoice.grand_total,
            })
            .collect();
        let ledger_payments = payments
            .iter()
            .filter(|payment| payment.customer_id == contact.id)
            .map(|payment| LedgerPaymentInput {
                id: payment.id.to_string(),
                reference_no: payment.reference_number.clone().unwrap_or_default(),
                date: payment.payment_date.clone().unwrap_or_else(|| payment.created_at.clone()),
                amount: if payment.payment_type.eq_ignore_ascii_case("CREDIT_NOTE") {
                    if payment.credit_amount > 0.0 {
                        payment.credit_amount
                    } else {
                        payment.amount
                    }
                } else {
                    payment.amount
                },
                is_credit_note: payment.payment_type.eq_ignore_ascii_case("CREDIT_NOTE"),
                payment_medium: payment.payment_medium.clone(),
            })
            .collect();
        customers.push(LedgerCustomerInput {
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
        });
    }

    let scope = if customers.len() == 1 { "single" } else { "all" };
    let mode = query.mode.unwrap_or_else(|| "consolidated".to_string());
    let request = LedgerPdfRequest {
        scope: scope.to_string(),
        mode,
        period_label: String::new(),
        period_from: None,
        period_to: None,
        generated_at: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_secs().to_string())
            .unwrap_or_default(),
        base_url: "https://mac.faizal.uk".to_string(),
        time_filter: query.time_filter.unwrap_or_else(|| "all".to_string()),
        custom_month: String::new(),
        custom_year: String::new(),
        search: String::new(),
        current_date_days: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|duration| (duration.as_secs() / 86_400) as i64)
            .unwrap_or(0),
        app_settings: HashMap::new(),
        customers,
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

#[derive(Deserialize, Default)]
struct InvoiceListQuery {
    customer_id: Option<String>,
}

async fn list_invoices(
    State(state): State<AppState>,
    Query(query): Query<InvoiceListQuery>,
) -> Response {
    let filter_customer_id = query
        .customer_id
        .as_deref()
        .and_then(|s| s.trim().parse::<i64>().ok());
    match state.db.list_invoices() {
        Ok(items) => {
            let contacts = state.db.list_contacts().unwrap_or_default();
            let mut items_map = state.db.list_all_invoice_items_map().unwrap_or_default();
            let values: Vec<_> = items
                .into_iter()
                .filter(|invoice| {
                    filter_customer_id
                        .map(|cid| invoice.customer_id == cid)
                        .unwrap_or(true)
                })
                .map(|invoice| {
                    let customer = contacts.iter().find(|c| c.id == invoice.customer_id);
                    let invoice_items = items_map.remove(&invoice.id).unwrap_or_default();
                    let mut value = serde_json::to_value(&invoice).unwrap_or_else(|_| json!({}));
                    if let Some(object) = value.as_object_mut() {
                        object.insert(
                            "customer_name".to_string(),
                            json!(customer.map(|c| c.name.as_str()).unwrap_or("Unknown")),
                        );
                        object.insert("reference_no".to_string(), json!(invoice.invoice_no));
                        object.insert("total".to_string(), json!(invoice.grand_total));
                        object.insert("subtotal".to_string(), json!(invoice.total_amount));
                        object.insert("items".to_string(), json!(invoice_items));
                    }
                    value
                })
                .collect();
            (StatusCode::OK, Json(ApiEnvelope::ok(values))).into_response()
        }
        Err(err) => db_error(err),
    }
}

async fn invoice_summary(State(state): State<AppState>) -> Response {
    let invoices = match state.db.list_invoices() {
        Ok(list) => list,
        Err(err) => return db_error(err),
    };
    let count = invoices.len();
    let total_amount: f64 = invoices.iter().map(|i| i.grand_total).sum();
    let total_gst: f64 = invoices.iter().map(|i| i.total_gst).sum();
    let total_discount: f64 = invoices.iter().map(|i| i.total_discount).sum();
    (
        StatusCode::OK,
        Json(ApiEnvelope::ok(json!({
            "count": count,
            "total_amount": total_amount,
            "total_gst": total_gst,
            "total_discount": total_discount,
        }))),
    )
        .into_response()
}

async fn invoice_item_count(State(state): State<AppState>, Path(id): Path<i64>) -> Response {
    match state.db.list_invoice_items(id) {
        Ok(items) => (
            StatusCode::OK,
            Json(ApiEnvelope::ok(json!({ "invoice_id": id, "count": items.len() }))),
        )
            .into_response(),
        Err(err) => db_error(err),
    }
}

async fn update_invoice_status(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(payload): Json<serde_json::Value>,
) -> Response {
    let status = payload
        .get("status")
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_string())
        .unwrap_or_default();
    if status.is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "ok": false, "error": DomainError::validation("status is required") })),
        )
            .into_response();
    }
    let existing = match state.db.get_invoice(id) {
        Ok(Some(inv)) => inv,
        Ok(None) => {
            return (
                StatusCode::NOT_FOUND,
                Json(json!({ "ok": false, "error": DomainError::not_found("Invoice") })),
            )
                .into_response();
        }
        Err(err) => return db_error(err),
    };
    let notes = Some(match existing.notes {
        Some(prev) if !prev.trim().is_empty() => format!("{prev} [status:{status}]"),
        _ => format!("[status:{status}]"),
    });
    let header = InvoiceInput {
        customer_id: existing.customer_id,
        invoice_no: existing.invoice_no,
        invoice_date: existing.invoice_date,
        due_date: existing.due_date,
        total_amount: existing.total_amount,
        total_discount: existing.total_discount,
        total_gst: existing.total_gst,
        round_off: existing.round_off,
        grand_total: existing.grand_total,
        previous_due: existing.previous_due,
        notes,
    };
    match state.db.update_invoice(id, &header) {
        Ok(Some(inv)) => (
            StatusCode::OK,
            Json(ApiEnvelope::ok(json!({ "invoice": inv, "status": status }))),
        )
            .into_response(),
        Ok(None) => (
            StatusCode::NOT_FOUND,
            Json(json!({ "ok": false, "error": DomainError::not_found("Invoice") })),
        )
            .into_response(),
        Err(err) => db_error(err),
    }
}

async fn get_payment(State(state): State<AppState>, Path(id): Path<i64>) -> Response {
    match state.db.list_payments() {
        Ok(list) => match list.into_iter().find(|p| p.id == id) {
            Some(p) => (StatusCode::OK, Json(ApiEnvelope::ok(p))).into_response(),
            None => (
                StatusCode::NOT_FOUND,
                Json(json!({ "ok": false, "error": DomainError::not_found("Payment") })),
            )
                .into_response(),
        },
        Err(err) => db_error(err),
    }
}

async fn payment_summary(State(state): State<AppState>) -> Response {
    let payments = match state.db.list_payments() {
        Ok(list) => list,
        Err(err) => return db_error(err),
    };
    let mut payment_count = 0usize;
    let mut credit_note_count = 0usize;
    let mut total_payments = 0.0f64;
    let mut total_credit_notes = 0.0f64;
    for p in payments {
        if p.payment_type.eq_ignore_ascii_case("CREDIT_NOTE") {
            credit_note_count += 1;
            total_credit_notes += if p.credit_amount > 0.0 { p.credit_amount } else { p.amount };
        } else {
            payment_count += 1;
            total_payments += p.amount;
        }
    }
    (
        StatusCode::OK,
        Json(ApiEnvelope::ok(json!({
            "payment_count": payment_count,
            "credit_note_count": credit_note_count,
            "total_payments": total_payments,
            "total_credit_notes": total_credit_notes,
            "total_collected": total_payments + total_credit_notes,
        }))),
    )
        .into_response()
}

async fn create_invoice(
    State(state): State<AppState>,
    Json(input): Json<InvoiceCreateInput>,
) -> Response {
    let customer_id = if let Some(id) = input.customer_id {
        if id <= 0 {
            return (
                StatusCode::BAD_REQUEST,
                Json(json!({ "ok": false, "error": DomainError::validation("Valid customer_id is required") })),
            )
                .into_response();
        }
        id
    } else if let Some(name) = input.customer_name.as_deref() {
        let contacts = match state.db.list_contacts() {
            Ok(contacts) => contacts,
            Err(err) => return db_error(err),
        };
        match contacts
            .into_iter()
            .find(|contact| contact.name.trim().eq_ignore_ascii_case(name.trim()))
        {
            Some(contact) => contact.id,
            None => {
                return (
                    StatusCode::BAD_REQUEST,
                    Json(json!({ "ok": false, "error": DomainError::validation("Customer not found") })),
                )
                    .into_response();
            }
        }
    } else {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "ok": false, "error": DomainError::validation("customer_id or customer_name is required") })),
        )
            .into_response();
    };

    let total_gst = input.total_gst;
    let invoice_no = input.invoice_no.clone().filter(|value| !value.trim().is_empty()).unwrap_or_else(|| {
        let date = input.invoice_date.as_deref();
        let year = date
            .and_then(|value| value.chars().take(4).collect::<String>().parse::<i32>().ok())
            .unwrap_or_else(|| chrono_year_now());
        let yy = year % 100;
        let prefix = if total_gst > 0.0 { "GST" } else { "NGST" };
        let existing = state.db.list_invoices().unwrap_or_default();
        let sequence = existing
            .iter()
            .filter(|invoice| invoice.invoice_no.starts_with(&format!("{prefix}-{yy:02}")))
            .filter_map(|invoice| invoice.invoice_no.chars().rev().take(4).collect::<String>().chars().rev().collect::<String>().parse::<i64>().ok())
            .max()
            .unwrap_or(0)
            + 1;
        format!("{prefix}-{yy:02}{sequence:04}")
    });

    let header = InvoiceInput {
        customer_id,
        invoice_no: invoice_no.clone(),
        invoice_date: input.invoice_date.clone(),
        due_date: input.due_date.clone(),
        total_amount: if input.total_amount > 0.0 { input.total_amount } else { input.subtotal },
        total_discount: input.total_discount,
        total_gst,
        round_off: input.round_off,
        grand_total: input.grand_total,
        previous_due: input.previous_due,
        notes: input.notes.clone(),
    };
    if let Err(err) = validate_invoice(&header) {
        return (StatusCode::BAD_REQUEST, Json(json!({ "ok": false, "error": err })))
            .into_response();
    }
    match state.db.create_invoice(&header) {
        Ok(invoice) => {
            let source_items = if !input.products.is_empty() { &input.products } else { &input.items };
            for item in source_items {
                let qty = if item.qty > 0.0 { item.qty } else { item.quantity };
                let final_amount = item.final_amount.unwrap_or(item.rate * qty);
                let _ = state.db.create_invoice_item(
                    invoice.id,
                    item.product_id,
                    item.variant_id,
                    item.batch_id,
                    qty.round() as i64,
                    item.rate,
                    item.gst_percent,
                    final_amount,
                );
            }
            let contact_name = state.db.list_contacts()
                .ok()
                .and_then(|contacts| contacts.into_iter().find(|c| c.id == customer_id).map(|c| c.name))
                .unwrap_or_else(|| input.customer_name.clone().unwrap_or_else(|| "Unknown".to_string()));
            let _ = state.events_tx.send(DomainEvent::InvoiceIssued {
                invoice_id: invoice.id.to_string(),
                contact_id: invoice.customer_id.to_string(),
            });
            let mut value = serde_json::to_value(&invoice).unwrap_or_else(|_| json!({}));
            if let Some(object) = value.as_object_mut() {
                object.insert("customer_name".to_string(), json!(contact_name));
                object.insert("reference_no".to_string(), json!(invoice_no));
                object.insert("items_count".to_string(), json!(source_items.len()));
            }
            (StatusCode::CREATED, Json(ApiEnvelope::ok(value))).into_response()
        }
        Err(err) => db_error(err),
    }
}

async fn get_invoice(State(state): State<AppState>, Path(id): Path<i64>) -> Response {
    match state.db.get_invoice(id) {
        Ok(Some(invoice)) => {
            let invoice_items = state.db.list_invoice_items(invoice.id).unwrap_or_default();
            let mut value = serde_json::to_value(&invoice).unwrap_or_else(|_| json!({}));
            if let Some(object) = value.as_object_mut() {
                object.insert("items".to_string(), json!(invoice_items));
            }
            (StatusCode::OK, Json(ApiEnvelope::ok(value))).into_response()
        }
        Ok(None) => (
            StatusCode::NOT_FOUND,
            Json(json!({ "ok": false, "error": DomainError::not_found("Invoice") })),
        )
            .into_response(),
        Err(err) => db_error(err),
    }
}

async fn update_invoice(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(payload): Json<serde_json::Value>,
) -> Response {
    let existing = match state.db.get_invoice(id) {
        Ok(Some(invoice)) => invoice,
        Ok(None) => {
            return (
                StatusCode::NOT_FOUND,
                Json(json!({ "ok": false, "error": DomainError::not_found("Invoice") })),
            )
                .into_response();
        }
        Err(err) => return db_error(err),
    };

    let opt_i64 = |key: &str| -> Option<i64> {
        payload.get(key).and_then(|v| {
            v.as_i64()
                .or_else(|| v.as_str().and_then(|s| s.trim().parse::<i64>().ok()))
        })
    };
    let opt_f64 = |key: &str| -> Option<f64> {
        payload.get(key).and_then(|v| {
            v.as_f64()
                .or_else(|| v.as_str().and_then(|s| s.trim().parse::<f64>().ok()))
        })
    };
    let opt_str = |key: &str| -> Option<String> {
        payload.get(key).and_then(|v| match v {
            serde_json::Value::String(s) => Some(s.clone()),
            serde_json::Value::Number(n) => Some(n.to_string()),
            _ => None,
        })
    };

    let customer_id = opt_i64("customer_id").unwrap_or(existing.customer_id);
    let invoice_no = opt_str("invoice_no")
        .filter(|value| !value.trim().is_empty())
        .unwrap_or(existing.invoice_no);
    let header = InvoiceInput {
        customer_id,
        invoice_no,
        invoice_date: if payload.get("invoice_date").is_some() {
            opt_str("invoice_date")
        } else {
            existing.invoice_date
        },
        due_date: if payload.get("due_date").is_some() {
            opt_str("due_date")
        } else {
            existing.due_date
        },
        total_amount: opt_f64("total_amount").unwrap_or(existing.total_amount),
        total_discount: opt_f64("total_discount").unwrap_or(existing.total_discount),
        total_gst: opt_f64("total_gst").unwrap_or(existing.total_gst),
        round_off: opt_f64("round_off").unwrap_or(existing.round_off),
        grand_total: opt_f64("grand_total").unwrap_or(existing.grand_total),
        previous_due: opt_f64("previous_due").unwrap_or(existing.previous_due),
        notes: if payload.get("notes").is_some() {
            opt_str("notes")
        } else {
            existing.notes
        },
    };
    if let Err(err) = validate_invoice(&header) {
        return (StatusCode::BAD_REQUEST, Json(json!({ "ok": false, "error": err }))).into_response();
    }
    match state.db.update_invoice(id, &header) {
        Ok(Some(invoice)) => (StatusCode::OK, Json(ApiEnvelope::ok(invoice))).into_response(),
        Ok(None) => (
            StatusCode::NOT_FOUND,
            Json(json!({ "ok": false, "error": DomainError::not_found("Invoice") })),
        )
            .into_response(),
        Err(err) => db_error(err),
    }
}

async fn delete_invoice(State(state): State<AppState>, Path(id): Path<i64>) -> Response {
    match state.db.delete_invoice(id) {
        Ok(true) => (StatusCode::OK, Json(json!({ "ok": true, "deleted_id": id }))).into_response(),
        Ok(false) => (
            StatusCode::NOT_FOUND,
            Json(json!({ "ok": false, "error": DomainError::not_found("Invoice") })),
        )
            .into_response(),
        Err(err) => db_error(err),
    }
}

async fn list_payments(State(state): State<AppState>) -> Response {
    match state.db.list_payments() {
        Ok(items) => {
            let contacts = state.db.list_contacts().unwrap_or_default();
            let values: Vec<_> = items
                .into_iter()
                .map(|payment| {
                    let customer_name = contacts
                        .iter()
                        .find(|contact| contact.id == payment.customer_id)
                        .map(|contact| contact.name.as_str())
                        .unwrap_or("Unknown");
                    let mut value = serde_json::to_value(&payment).unwrap_or_else(|_| json!({}));
                    if let Some(object) = value.as_object_mut() {
                        object.insert("customer_name".to_string(), json!(customer_name));
                        object.insert("method".to_string(), json!(payment.payment_medium));
                    }
                    value
                })
                .collect();
            (StatusCode::OK, Json(ApiEnvelope::ok(values))).into_response()
        }
        Err(err) => db_error(err),
    }
}

fn parse_payment_payload(
    state: &AppState,
    payload: &serde_json::Value,
    default_type: &str,
) -> PaymentInput {
    let opt_i64 = |key: &str| -> Option<i64> {
        payload.get(key).and_then(|v| {
            v.as_i64()
                .or_else(|| v.as_str().and_then(|s| s.trim().parse::<i64>().ok()))
        })
    };
    let opt_f64 = |key: &str| -> Option<f64> {
        payload.get(key).and_then(|v| {
            v.as_f64()
                .or_else(|| v.as_str().and_then(|s| s.trim().parse::<f64>().ok()))
        })
    };
    let opt_str = |key: &str| -> Option<String> {
        payload.get(key).and_then(|v| match v {
            serde_json::Value::String(s) => Some(s.clone()),
            serde_json::Value::Number(n) => Some(n.to_string()),
            _ => None,
        })
    };

    let mut customer_id = opt_i64("customer_id")
        .or_else(|| opt_i64("customerId"))
        .unwrap_or(0);
    if customer_id <= 0 {
        if let Some(cname) = opt_str("customer_name").or_else(|| opt_str("customerName")) {
            let trimmed = cname.trim();
            if !trimmed.is_empty() {
                customer_id = state
                    .db
                    .list_contacts()
                    .ok()
                    .and_then(|list| {
                        list.into_iter()
                            .find(|c| c.name.eq_ignore_ascii_case(trimmed))
                            .map(|c| c.id)
                    })
                    .unwrap_or(0);
            }
        }
    }

    let amount = opt_f64("amount").unwrap_or(0.0);
    let mut credit_amount = opt_f64("credit_amount").unwrap_or(0.0);
    if default_type == "CREDIT_NOTE" && credit_amount <= 0.0 && amount > 0.0 {
        credit_amount = amount;
    }

    PaymentInput {
        customer_id,
        payment_type: Some(opt_str("type").unwrap_or_else(|| default_type.to_string())),
        amount,
        credit_amount,
        reason: opt_str("reason"),
        payment_medium: opt_str("payment_medium").or_else(|| opt_str("payment_method")),
        reference_number: opt_str("reference_number").or_else(|| opt_str("reference")),
        payment_date: opt_str("payment_date").or_else(|| opt_str("date")),
        invoice_id: opt_i64("invoice_id").or_else(|| opt_i64("invoiceId")),
        notes: opt_str("notes"),
    }
}

async fn create_payment(
    State(state): State<AppState>,
    Json(payload): Json<serde_json::Value>,
) -> Response {
    let input = parse_payment_payload(&state, &payload, "PAYMENT");
    if let Err(err) = validate_payment(&input) {
        return (StatusCode::BAD_REQUEST, Json(json!({ "ok": false, "error": err })))
            .into_response();
    }
    match state.db.create_payment(&input) {
        Ok(payment) => {
            if let Some(inv_id) = payment.invoice_id {
                let _ = state.events_tx.send(DomainEvent::InvoicePaid {
                    invoice_id: inv_id.to_string(),
                    amount_minor: (payment.amount * 100.0).round() as i64,
                });
            }
            (StatusCode::CREATED, Json(ApiEnvelope::ok(payment))).into_response()
        }
        Err(err) => db_error(err),
    }
}

async fn create_credit_note(
    State(state): State<AppState>,
    Json(payload): Json<serde_json::Value>,
) -> Response {
    let mut input = parse_payment_payload(&state, &payload, "CREDIT_NOTE");
    input.payment_type = Some("CREDIT_NOTE".to_string());
    if input.credit_amount <= 0.0 && input.amount > 0.0 {
        input.credit_amount = input.amount;
    }
    if let Err(err) = validate_payment(&input) {
        return (StatusCode::BAD_REQUEST, Json(json!({ "ok": false, "error": err }))).into_response();
    }
    match state.db.create_payment(&input) {
        Ok(payment) => {
            if let Some(inv_id) = payment.invoice_id {
                let _ = state.events_tx.send(DomainEvent::InvoicePaid {
                    invoice_id: inv_id.to_string(),
                    amount_minor: (payment.credit_amount * 100.0).round() as i64,
                });
            }
            (StatusCode::CREATED, Json(ApiEnvelope::ok(payment))).into_response()
        }
        Err(err) => db_error(err),
    }
}

async fn update_payment(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(payload): Json<serde_json::Value>,
) -> Response {
    let existing = match state.db.list_payments() {
        Ok(list) => match list.into_iter().find(|p| p.id == id) {
            Some(p) => p,
            None => {
                return (
                    StatusCode::NOT_FOUND,
                    Json(json!({ "ok": false, "error": DomainError::not_found("Payment") })),
                )
                    .into_response();
            }
        },
        Err(err) => return db_error(err),
    };

    let opt_i64 = |key: &str| -> Option<i64> {
        payload.get(key).and_then(|v| {
            v.as_i64()
                .or_else(|| v.as_str().and_then(|s| s.trim().parse::<i64>().ok()))
        })
    };
    let opt_f64 = |key: &str| -> Option<f64> {
        payload.get(key).and_then(|v| {
            v.as_f64()
                .or_else(|| v.as_str().and_then(|s| s.trim().parse::<f64>().ok()))
        })
    };
    let opt_str = |key: &str| -> Option<String> {
        payload.get(key).and_then(|v| match v {
            serde_json::Value::String(s) => Some(s.clone()),
            serde_json::Value::Number(n) => Some(n.to_string()),
            _ => None,
        })
    };

    let merged = PaymentInput {
        customer_id: opt_i64("customer_id").unwrap_or(existing.customer_id),
        payment_type: opt_str("type").or(Some(existing.payment_type)),
        amount: opt_f64("amount").unwrap_or(existing.amount),
        credit_amount: opt_f64("credit_amount").unwrap_or(existing.credit_amount),
        reason: if payload.get("reason").is_some() {
            opt_str("reason")
        } else {
            existing.reason
        },
        payment_medium: if payload.get("payment_medium").is_some() {
            opt_str("payment_medium")
        } else {
            existing.payment_medium
        },
        reference_number: if payload.get("reference_number").is_some() {
            opt_str("reference_number")
        } else {
            existing.reference_number
        },
        payment_date: opt_str("payment_date")
            .or_else(|| opt_str("created_at"))
            .or(existing.payment_date),
        invoice_id: if payload.get("invoice_id").is_some() {
            opt_i64("invoice_id")
        } else {
            existing.invoice_id
        },
        notes: if payload.get("notes").is_some() {
            opt_str("notes")
        } else {
            existing.notes
        },
    };

    match state.db.update_payment(id, &merged) {
        Ok(Some(payment)) => (StatusCode::OK, Json(ApiEnvelope::ok(payment))).into_response(),
        Ok(None) => (
            StatusCode::NOT_FOUND,
            Json(json!({ "ok": false, "error": DomainError::not_found("Payment") })),
        )
            .into_response(),
        Err(err) => db_error(err),
    }
}

async fn delete_payment(State(state): State<AppState>, Path(id): Path<i64>) -> Response {
    match state.db.delete_payment(id) {
        Ok(true) => (StatusCode::OK, Json(json!({ "ok": true, "deleted_id": id }))).into_response(),
        Ok(false) => (
            StatusCode::NOT_FOUND,
            Json(json!({ "ok": false, "error": DomainError::not_found("Payment") })),
        )
            .into_response(),
        Err(err) => db_error(err),
    }
}

fn db_error(err: DomainError) -> Response {
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        Json(json!({ "ok": false, "error": err })),
    )
        .into_response()
}

fn chrono_year_now() -> i32 {
    use std::time::{SystemTime, UNIX_EPOCH};
    let days = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs() / 86_400)
        .unwrap_or(0);
    1970 + (days / 365) as i32
}
