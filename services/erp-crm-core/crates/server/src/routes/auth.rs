//! Auth endpoints (`/api/v1/auth/register`, `/api/v1/auth/login`, `/api/v1/auth/me`).

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Extension, Json, Router};
use erp_shared_kernel::ApiEnvelope;
use serde::Deserialize;
use serde_json::json;

use crate::auth::{hash_password, sign_jwt, verify_password, AuthClaims};
use crate::AppState;

const TOKEN_TTL_SECS: u64 = 60 * 60 * 24; // 24h

#[derive(Deserialize)]
pub struct RegisterRequest {
    pub username: String,
    pub password: String,
    pub full_name: Option<String>,
    pub email: Option<String>,
    pub role: Option<String>,
}

#[derive(Deserialize)]
pub struct LoginRequest {
    pub username: String,
    pub password: String,
}

pub fn public_router() -> Router<AppState> {
    Router::new()
        .route("/register", post(register))
        .route("/login", post(login))
}

pub fn protected_router() -> Router<AppState> {
    Router::new().route("/me", get(me))
}

async fn register(State(state): State<AppState>, Json(req): Json<RegisterRequest>) -> Response {
    let username = req.username.trim();
    if username.is_empty() || req.password.len() < 8 {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({
                "ok": false,
                "error": {
                    "code": "VALIDATION_ERROR",
                    "message": "username is required and password must be at least 8 characters"
                }
            })),
        )
            .into_response();
    }

    let role = req.role.as_deref().unwrap_or("worker");
    let salt = format!("erp_{username}");
    let stored_hash = format!("{salt}:{}", hash_password(&req.password, &salt));

    match state.db.create_user(
        username,
        &stored_hash,
        req.full_name.as_deref(),
        req.email.as_deref(),
        role,
    ) {
        Ok(user_id) => (
            StatusCode::CREATED,
            Json(ApiEnvelope::ok(json!({
                "id": user_id,
                "username": username,
                "role": role
            }))),
        )
            .into_response(),
        Err(err) => (
            StatusCode::CONFLICT,
            Json(json!({ "ok": false, "error": err })),
        )
            .into_response(),
    }
}

async fn login(State(state): State<AppState>, Json(req): Json<LoginRequest>) -> Response {
    let username = req.username.trim();
    let Some(secret) = state.config.jwt_secret.as_deref() else {
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(json!({
                "ok": false,
                "error": {
                    "code": "AUTH_NOT_CONFIGURED",
                    "message": "ERP_JWT_SECRET must be set to issue login tokens"
                }
            })),
        )
            .into_response();
    };

    match state.db.find_user_for_login(username) {
        Ok(Some((user_id, role, stored_hash))) if verify_password(&req.password, &stored_hash) => {
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            let claims = AuthClaims {
                sub: user_id.clone(),
                role: role.clone(),
                exp: now + TOKEN_TTL_SECS,
            };
            let token = sign_jwt(&claims, secret);
            let refresh_token = state
                .db
                .issue_refresh_token(&user_id, &role)
                .unwrap_or_default();
            (
                StatusCode::OK,
                Json(ApiEnvelope::ok(json!({
                    "access_token": token,
                    "refresh_token": refresh_token,
                    "token_type": "Bearer",
                    "expires_in": TOKEN_TTL_SECS,
                    "user": { "id": user_id, "username": username, "role": role }
                }))),
            )
                .into_response()
        }
        Ok(_) => (
            StatusCode::UNAUTHORIZED,
            Json(json!({
                "ok": false,
                "error": { "code": "INVALID_CREDENTIALS", "message": "Invalid username or password" }
            })),
        )
            .into_response(),
        Err(err) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "ok": false, "error": err })),
        )
            .into_response(),
    }
}

async fn me(claims: Option<Extension<AuthClaims>>) -> Response {
    match claims {
        Some(Extension(c)) => (StatusCode::OK, Json(ApiEnvelope::ok(c))).into_response(),
        None => (
            StatusCode::UNAUTHORIZED,
            Json(json!({
                "ok": false,
                "error": { "code": "UNAUTHORIZED", "message": "Authentication required" }
            })),
        )
            .into_response(),
    }
}
