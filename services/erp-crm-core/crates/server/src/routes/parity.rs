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
    Router::new().route("/auth/refresh", post(refresh_token))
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
