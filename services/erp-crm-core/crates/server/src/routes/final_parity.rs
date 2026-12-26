//! Final local parity routes:
//! - `POST /api/v1/system/seed` (idempotent setup-data seeding)
//! - `GET  /api/v1/analytics/range?from=YYYY-MM-DD&to=YYYY-MM-DD`
//! - `POST /api/v1/billing/webhooks/razorpay` (fail-closed webhook receiver)
//! - `POST /api/v1/auth/nexus/verify-token` (validates shared HS256 Nexus token)

use axum::extract::{Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use erp_shared_kernel::ApiEnvelope;
use serde::Deserialize;
use serde_json::json;

use crate::auth::verify_jwt;
use crate::seed::seed_defaults;
use crate::AppState;

#[derive(Deserialize)]
pub struct DateRangeQuery {
    pub from: Option<String>,
    pub to: Option<String>,
}

#[derive(Deserialize)]
pub struct VerifyTokenRequest {
    pub token: String,
}

pub fn public_router() -> Router<AppState> {
    Router::new()
        .route("/auth/nexus/verify-token", post(verify_nexus_token))
        .route("/billing/webhooks/razorpay", post(razorpay_webhook))
}

pub fn protected_router() -> Router<AppState> {
    Router::new()
        .route("/system/seed", post(run_seed))
        .route("/analytics/range", get(analytics_range))
}

async fn run_seed(State(state): State<AppState>) -> Response {
    match seed_defaults(&state.db) {
        Ok(report) => (StatusCode::OK, Json(ApiEnvelope::ok(report))).into_response(),
        Err(err) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "ok": false, "error": err })),
        )
            .into_response(),
    }
}

async fn analytics_range(
    State(state): State<AppState>,
    Query(q): Query<DateRangeQuery>,
) -> Response {
    let from = q.from.unwrap_or_else(|| "1970-01-01".to_string());
    let to = q.to.unwrap_or_else(|| "2099-12-31".to_string());
    match state.db.get_analytics_range(&from, &to) {
        Ok(data) => (StatusCode::OK, Json(ApiEnvelope::ok(data))).into_response(),
        Err(err) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "ok": false, "error": err })),
        )
            .into_response(),
    }
}

async fn razorpay_webhook(headers: HeaderMap, body: axum::body::Bytes) -> Response {
    let secret = std::env::var("ERP_RAZORPAY_WEBHOOK_SECRET")
        .ok()
        .filter(|s| !s.trim().is_empty());
    let Some(secret) = secret else {
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(json!({
                "ok": false,
                "error": {
                    "code": "WEBHOOK_NOT_CONFIGURED",
                    "message": "ERP_RAZORPAY_WEBHOOK_SECRET must be set to accept Razorpay webhooks"
                }
            })),
        )
            .into_response();
    };
    let sig = headers
        .get("x-razorpay-signature")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    if sig.is_empty() || body.is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({
                "ok": false,
                "error": { "code": "INVALID_WEBHOOK", "message": "Missing signature or payload" }
            })),
        )
            .into_response();
    }
    if !crate::auth::verify_hmac_sha256_hex(&secret, &body, sig) {
        return (
            StatusCode::UNAUTHORIZED,
            Json(json!({
                "ok": false,
                "error": { "code": "INVALID_SIGNATURE", "message": "Razorpay HMAC-SHA256 verification failed" }
            })),
        )
            .into_response();
    }
    (
        StatusCode::OK,
        Json(ApiEnvelope::ok(json!({
            "accepted": true,
            "verified": true,
            "bytes": body.len()
        }))),
    )
        .into_response()
}

async fn verify_nexus_token(
    State(state): State<AppState>,
    Json(req): Json<VerifyTokenRequest>,
) -> Response {
    let Some(secret) = state.config.jwt_secret.as_deref() else {
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(json!({
                "ok": false,
                "error": { "code": "AUTH_NOT_CONFIGURED", "message": "ERP_JWT_SECRET required" }
            })),
        )
            .into_response();
    };
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    match verify_jwt(req.token.trim(), secret, now) {
        Ok(claims) => (
            StatusCode::OK,
            Json(ApiEnvelope::ok(json!({
                "valid": true,
                "claims": claims
            }))),
        )
            .into_response(),
        Err(reason) => (
            StatusCode::UNAUTHORIZED,
            Json(json!({
                "ok": false,
                "error": { "code": "INVALID_TOKEN", "message": reason }
            })),
        )
            .into_response(),
    }
}
