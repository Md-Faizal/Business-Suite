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
        .route("/:id/tracking", get(get_customer_tracking))
}

async fn get_customer_tracking(
    State(state): State<AppState>,
    Path(identifier): Path<String>,
) -> Response {
    let trimmed = identifier.trim();
    let contacts = match state.db.list_contacts() {
        Ok(c) => c,
        Err(err) => return domain_error_response(err),
    };
    let contact = contacts.into_iter().find(|c| {
        trimmed.parse::<i64>().ok() == Some(c.id)
            || c.ledger_token
                .as_deref()
                .map(|t| t.eq_ignore_ascii_case(trimmed))
                .unwrap_or(false)
            || c.name.eq_ignore_ascii_case(trimmed)
    });
    let Some(c) = contact else {
        return (
            StatusCode::NOT_FOUND,
            Json(json!({ "ok": false, "error": DomainError::not_found("Customer") })),
        )
            .into_response();
    };

    let mut logs: Vec<serde_json::Value> = Vec::new();
    let mut sources: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    if let Ok(conn) = state.db.lock() {
        if let Ok(mut stmt) = conn.prepare(
            "SELECT id, event_type, COALESCE(source, 'direct'), metadata_json, ip_address, user_agent, created_at
             FROM ledger_events
             WHERE contact_id = ?1 OR (?2 != '' AND LOWER(COALESCE(token, '')) = LOWER(?2))
             ORDER BY id DESC
             LIMIT 100",
        ) {
            let token_str = c.ledger_token.clone().unwrap_or_default();
            if let Ok(rows) = stmt.query_map(rusqlite::params![c.id, token_str], |r| {
                let src: String = r.get(2)?;
                let meta: Option<String> = r.get(3)?;
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, String>(1)?,
                    src,
                    meta,
                    r.get::<_, Option<String>>(4)?,
                    r.get::<_, Option<String>>(5)?,
                    r.get::<_, String>(6)?,
                ))
            }) {
                for row in rows.flatten() {
                    *sources.entry(row.2.clone()).or_insert(0) += 1;
                    let parsed_meta = row
                        .3
                        .as_deref()
                        .and_then(|s| serde_json::from_str::<serde_json::Value>(s).ok())
                        .unwrap_or_else(|| json!({}));
                    logs.push(json!({
                        "id": row.0,
                        "event_type": row.1,
                        "source": row.2,
                        "metadata": parsed_meta,
                        "ip_address": row.4,
                        "user_agent": row.5,
                        "created_at": row.6,
                    }));
                }
            }
        }
    }

    let total_views = logs.len();
    let last_viewed_at = logs.first().and_then(|l| l.get("created_at").cloned());
    let status = if total_views >= 3 {
        "ENGAGED"
    } else if total_views >= 1 {
        "SEEN"
    } else {
        "UNOPENED"
    };

    (
        StatusCode::OK,
        Json(ApiEnvelope::ok(json!({
            "customer": {
                "id": c.id,
                "name": c.name,
                "ledger_token": c.ledger_token,
            },
            "summary": {
                "status": status,
                "total_views": total_views,
                "last_viewed_at": last_viewed_at,
            },
            "freshness": {
                "status": if total_views > 0 { "ALL_CAUGHT_UP" } else { "PENDING" },
            },
            "sources": sources,
            "logs": logs,
        }))),
    )
        .into_response()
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
