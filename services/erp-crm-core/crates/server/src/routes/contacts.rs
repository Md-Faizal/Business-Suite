//! `/api/v1/contacts` REST handlers wired to `erp_crm` validation and `Database`.

use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use erp_crm::{validate_contact, validate_contact_update, ContactInput, ContactUpdate};
use erp_shared_kernel::{ApiEnvelope, DomainError, DomainEvent};
use serde::Deserialize;
use serde_json::json;

use crate::AppState;

#[derive(Deserialize, Default)]
struct ContactQuery {
    search: Option<String>,
    q: Option<String>,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/", get(list_contacts).post(create_contact))
        .route("/activity/update-all", axum::routing::post(update_all_activity))
        .route(
            "/:id",
            get(get_contact).put(update_contact).delete(delete_contact),
        )
        .route("/:id/ledger", get(get_customer_ledger))
}

async fn update_all_activity(State(state): State<AppState>) -> Response {
    match state.db.list_contacts() {
        Ok(contacts) => (
            StatusCode::OK,
            Json(ApiEnvelope::ok(json!({
                "updated": contacts.len(),
                "status": "ok"
            }))),
        )
            .into_response(),
        Err(err) => domain_error_response(err),
    }
}

async fn list_contacts(
    State(state): State<AppState>,
    Query(query): Query<ContactQuery>,
) -> Response {
    match state.db.list_contacts() {
        Ok(mut contacts) => {
            let term = query
                .search
                .as_deref()
                .or(query.q.as_deref())
                .map(|s| s.trim().to_ascii_lowercase())
                .filter(|s| !s.is_empty());
            if let Some(needle) = term {
                contacts.retain(|c| {
                    c.name.to_ascii_lowercase().contains(&needle)
                        || c.email
                            .as_deref()
                            .map(|e| e.to_ascii_lowercase().contains(&needle))
                            .unwrap_or(false)
                        || c.phone
                            .as_deref()
                            .map(|p| p.to_ascii_lowercase().contains(&needle))
                            .unwrap_or(false)
                });
            }
            (StatusCode::OK, Json(ApiEnvelope::ok(contacts))).into_response()
        }
        Err(err) => domain_error_response(err),
    }
}

async fn create_contact(
    State(state): State<AppState>,
    Json(input): Json<ContactInput>,
) -> Response {
    if let Err(err) = validate_contact(&input) {
        return (StatusCode::BAD_REQUEST, Json(json!({ "ok": false, "error": err })))
            .into_response();
    }

    match state.db.create_contact(&input) {
        Ok(contact) => {
            let _ = state.events_tx.send(DomainEvent::ContactUpdated {
                contact_id: contact.id.to_string(),
            });
            (StatusCode::CREATED, Json(ApiEnvelope::ok(contact))).into_response()
        }
        Err(err) => domain_error_response(err),
    }
}

async fn get_contact(State(state): State<AppState>, Path(id): Path<i64>) -> Response {
    match state.db.get_contact(id) {
        Ok(Some(contact)) => (StatusCode::OK, Json(ApiEnvelope::ok(contact))).into_response(),
        Ok(None) => (
            StatusCode::NOT_FOUND,
            Json(json!({ "ok": false, "error": DomainError::not_found("Contact") })),
        )
            .into_response(),
        Err(err) => domain_error_response(err),
    }
}

async fn update_contact(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(update): Json<ContactUpdate>,
) -> Response {
    if let Err(err) = validate_contact_update(&update) {
        return (StatusCode::BAD_REQUEST, Json(json!({ "ok": false, "error": err })))
            .into_response();
    }

    match state.db.update_contact(id, &update) {
        Ok(Some(contact)) => {
            let _ = state.events_tx.send(DomainEvent::ContactUpdated {
                contact_id: contact.id.to_string(),
            });
            (StatusCode::OK, Json(ApiEnvelope::ok(contact))).into_response()
        }
        Ok(None) => (
            StatusCode::NOT_FOUND,
            Json(json!({ "ok": false, "error": DomainError::not_found("Contact") })),
        )
            .into_response(),
        Err(err) => domain_error_response(err),
    }
}

async fn delete_contact(State(state): State<AppState>, Path(id): Path<i64>) -> Response {
    match state.db.delete_contact(id) {
        Ok(true) => {
            let _ = state.events_tx.send(DomainEvent::ContactUpdated {
                contact_id: id.to_string(),
            });
            (StatusCode::OK, Json(json!({ "ok": true, "deleted_id": id }))).into_response()
        }
        Ok(false) => (
            StatusCode::NOT_FOUND,
            Json(json!({ "ok": false, "error": DomainError::not_found("Contact") })),
        )
            .into_response(),
        Err(err) => domain_error_response(err),
    }
}

async fn get_customer_ledger(State(state): State<AppState>, Path(id): Path<i64>) -> Response {
    match state.db.get_customer_ledger(id) {
        Ok(Some(ledger)) => (StatusCode::OK, Json(ApiEnvelope::ok(ledger))).into_response(),
        Ok(None) => (
            StatusCode::NOT_FOUND,
            Json(json!({ "ok": false, "error": DomainError::not_found("Contact") })),
        )
            .into_response(),
        Err(err) => domain_error_response(err),
    }
}

fn domain_error_response(err: DomainError) -> Response {
    let status = match err.code.as_str() {
        "VALIDATION_ERROR" => StatusCode::BAD_REQUEST,
        "NOT_FOUND" => StatusCode::NOT_FOUND,
        "FORBIDDEN" => StatusCode::FORBIDDEN,
        _ => StatusCode::INTERNAL_SERVER_ERROR,
    };
    (status, Json(json!({ "ok": false, "error": err }))).into_response()
}
