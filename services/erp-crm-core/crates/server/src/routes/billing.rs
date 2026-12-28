//! `/api/v1/invoices` and `/api/v1/payments` REST handlers.

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use erp_billing::{validate_invoice, validate_payment, InvoiceInput, PaymentInput};
use erp_shared_kernel::{ApiEnvelope, DomainError, DomainEvent};
use serde_json::json;

use crate::AppState;

pub fn invoices_router() -> Router<AppState> {
    Router::new()
        .route("/", get(list_invoices).post(create_invoice))
        .route("/ledger/recalculate", axum::routing::post(recalculate_ledger))
        .route("/customers/outstanding", get(outstanding_customers))
        .route("/creditnotes", get(list_credit_notes))
        .route("/:id", get(get_invoice).delete(delete_invoice))
}

pub fn payments_router() -> Router<AppState> {
    Router::new()
        .route("/", get(list_payments).post(create_payment))
        .route("/total-collected", get(total_collected))
        .route("/next-reference", get(next_payment_reference))
        .route("/next-credit-reference", get(next_credit_reference))
}

pub fn billing_ledger_router() -> Router<AppState> {
    Router::new()
        .route("/ledger/customers", get(ledger_customers))
        .route("/ledger/recalculate", axum::routing::post(recalculate_ledger))
        .route("/payment-links", get(list_payment_links))
        .route(
            "/preference/:customer/:product",
            get(get_customer_preference),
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
                .map(|p| p.amount)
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

async fn list_payment_links() -> Response {
    (StatusCode::OK, Json(ApiEnvelope::ok(json!([])))).into_response()
}

async fn get_customer_preference() -> Response {
    (
        StatusCode::OK,
        Json(json!({ "ok": true, "success": true, "status": "success", "data": null })),
    )
        .into_response()
}

async fn recalculate_ledger(State(state): State<AppState>) -> Response {
    let count = state.db.list_contacts().map(|c| c.len()).unwrap_or(0);
    (
        StatusCode::OK,
        Json(ApiEnvelope::ok(json!({
            "recalculated": true,
            "customers": count
        }))),
    )
        .into_response()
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
            let total_bills: f64 = invoices
                .iter()
                .filter(|inv| inv.customer_id == c.id)
                .map(|inv| inv.grand_total)
                .sum();
            let total_payments: f64 = payments
                .iter()
                .filter(|p| p.customer_id == c.id)
                .map(|p| p.amount)
                .sum();
            let balance = c.opening_balance + total_bills - total_payments;
            json!({
                "id": c.id,
                "name": c.name,
                "email": c.email,
                "phone": c.phone,
                "active": c.active,
                "opening_balance": c.opening_balance,
                "total_bills": total_bills,
                "total_payments": total_payments,
                "balance_due": balance,
                "outstanding_balance": balance,
            })
        })
        .collect();

    (StatusCode::OK, Json(ApiEnvelope::ok(rows))).into_response()
}

async fn list_invoices(State(state): State<AppState>) -> Response {
    match state.db.list_invoices() {
        Ok(items) => (StatusCode::OK, Json(ApiEnvelope::ok(items))).into_response(),
        Err(err) => db_error(err),
    }
}

async fn create_invoice(
    State(state): State<AppState>,
    Json(input): Json<InvoiceInput>,
) -> Response {
    if let Err(err) = validate_invoice(&input) {
        return (StatusCode::BAD_REQUEST, Json(json!({ "ok": false, "error": err })))
            .into_response();
    }
    match state.db.create_invoice(&input) {
        Ok(invoice) => {
            let _ = state.events_tx.send(DomainEvent::InvoiceIssued {
                invoice_id: invoice.id.to_string(),
                contact_id: invoice.customer_id.to_string(),
            });
            (StatusCode::CREATED, Json(ApiEnvelope::ok(invoice))).into_response()
        }
        Err(err) => db_error(err),
    }
}

async fn get_invoice(State(state): State<AppState>, Path(id): Path<i64>) -> Response {
    match state.db.get_invoice(id) {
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
        Ok(items) => (StatusCode::OK, Json(ApiEnvelope::ok(items))).into_response(),
        Err(err) => db_error(err),
    }
}

async fn create_payment(
    State(state): State<AppState>,
    Json(input): Json<PaymentInput>,
) -> Response {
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

fn db_error(err: DomainError) -> Response {
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        Json(json!({ "ok": false, "error": err })),
    )
        .into_response()
}
