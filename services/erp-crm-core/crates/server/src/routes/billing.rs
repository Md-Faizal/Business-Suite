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
        .route("/:id", get(get_invoice).delete(delete_invoice))
}

pub fn payments_router() -> Router<AppState> {
    Router::new().route("/", get(list_payments).post(create_payment))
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
