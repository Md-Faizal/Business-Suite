//! Nexus Central Auth bridge mounted at `/api/v1/auth/nexus/*`.
//! Mirrors `nexus-auth-gateway.js` WITHOUT hard-coded fallback secrets:
//! - Same-origin proxy to `NEXUS_AUTH_HUB_URL` (eliminates browser CORS failures).
//! - Graceful fallback to local ERP+CRM JWT login when the Central Hub is unreachable
//!   or returns non-auth gateway/fallback errors (404/405/5xx).

use std::time::Duration;

use axum::extract::State;
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use erp_shared_kernel::ApiEnvelope;
use serde::Deserialize;
use serde_json::json;

use crate::auth::{sign_jwt, verify_jwt, verify_password, AuthClaims};
use crate::AppState;

const TOKEN_TTL_SECS: u64 = 60 * 60 * 24; // 24h

#[derive(Deserialize)]
pub struct NexusLoginRequest {
    pub identifier: String,
    pub password: String,
    #[serde(alias = "deviceName")]
    pub device_name: Option<String>,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/status", get(nexus_status))
        .route("/login", post(nexus_login))
        .route("/logout", post(nexus_logout))
        .route("/me", get(nexus_me))
        .route("/google/config", get(google_config))
        .route(
            "/webauthn/authentication-options",
            get(webauthn_authentication_options),
        )
}

async fn nexus_status(State(state): State<AppState>) -> Response {
    (
        StatusCode::OK,
        Json(ApiEnvelope::ok(json!({
            "auth_provider": "nexus-central-auth",
            "hub_url": state.config.nexus_auth_hub_url,
            "app_id": state.config.nexus_app_id,
            "internal_key_configured": state.config.nexus_internal_key.is_some(),
            "local_fallback_available": state.config.jwt_secret.is_some(),
        }))),
    )
        .into_response()
}

async fn nexus_logout() -> Response {
    (
        StatusCode::OK,
        Json(ApiEnvelope::ok(json!({ "logged_out": true }))),
    )
        .into_response()
}

async fn nexus_me(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let Some(secret) = state.config.jwt_secret.as_deref() else {
        return (
            StatusCode::UNAUTHORIZED,
            Json(json!({
                "ok": false,
                "error": { "code": "UNAUTHORIZED", "message": "Auth secret not configured" }
            })),
        )
            .into_response();
    };

    let token = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .map(str::trim)
        .filter(|s| !s.is_empty());

    let Some(token) = token else {
        return (
            StatusCode::UNAUTHORIZED,
            Json(json!({
                "ok": false,
                "error": { "code": "UNAUTHORIZED", "message": "Missing Bearer token" }
            })),
        )
            .into_response();
    };

    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);

    match verify_jwt(token, secret, now) {
        Ok(claims) => (
            StatusCode::OK,
            Json(ApiEnvelope::ok(json!({
                "profile": {
                    "id": claims.sub,
                    "role": claims.role,
                },
                "claims": claims,
            }))),
        )
            .into_response(),
        Err(reason) => (
            StatusCode::UNAUTHORIZED,
            Json(json!({
                "ok": false,
                "error": { "code": "UNAUTHORIZED", "message": reason }
            })),
        )
            .into_response(),
    }
}

async fn google_config() -> Response {
    (
        StatusCode::OK,
        Json(ApiEnvelope::ok(json!({
            "enabled": false,
            "clientId": null,
        }))),
    )
        .into_response()
}

async fn webauthn_authentication_options() -> Response {
    (
        StatusCode::OK,
        Json(ApiEnvelope::ok(json!({
            "enabled": false,
            "options": null,
        }))),
    )
        .into_response()
}

fn try_local_fallback_login(state: &AppState, identifier: &str, password: &str) -> Option<Response> {
    let secret = state.config.jwt_secret.as_deref()?;
    match state.db.find_user_for_login(identifier) {
        Ok(Some((user_id, role, stored_hash))) if verify_password(password, &stored_hash) => {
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
            Some(
                (
                    StatusCode::OK,
                    Json(ApiEnvelope::ok(json!({
                        "access_token": token,
                        "refresh_token": refresh_token,
                        "token_type": "Bearer",
                        "expires_in": TOKEN_TTL_SECS,
                        "role": role,
                        "auth_source": "local-fallback",
                        "user": { "id": user_id, "username": identifier, "role": role }
                    }))),
                )
                    .into_response(),
            )
        }
        _ => None,
    }
}

async fn nexus_login(
    State(state): State<AppState>,
    Json(req): Json<NexusLoginRequest>,
) -> Response {
    let identifier = req.identifier.trim();
    if identifier.is_empty() || req.password.is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({
                "ok": false,
                "error": { "code": "VALIDATION_ERROR", "message": "identifier and password are required" }
            })),
        )
            .into_response();
    }

    let url = format!("{}/login", state.config.nexus_auth_hub_url);
    let mut payload = json!({
        "password": req.password,
        "device_name": req.device_name.as_deref().unwrap_or("MacOS Web Desktop"),
        "app_id": state.config.nexus_app_id,
    });
    if identifier.contains('@') {
        payload["email"] = json!(identifier);
    } else {
        payload["username"] = json!(identifier);
    }

    let client = match reqwest::Client::builder()
        .timeout(Duration::from_secs(5))
        .build()
    {
        Ok(c) => c,
        Err(e) => {
            if let Some(resp) = try_local_fallback_login(&state, identifier, &req.password) {
                return resp;
            }
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "ok": false, "error": { "code": "HTTP_CLIENT_ERROR", "message": e.to_string() } })),
            )
                .into_response();
        }
    };

    let mut request = client
        .post(&url)
        .header("X-Client-App", "erp-crm-core")
        .json(&payload);
    if let Some(key) = state.config.nexus_internal_key.as_deref() {
        request = request.header("x-nexus-internal-key", key);
    }

    match request.send().await {
        Ok(resp) => {
            let status = StatusCode::from_u16(resp.status().as_u16())
                .unwrap_or(StatusCode::BAD_GATEWAY);
            let is_json = resp
                .headers()
                .get(header::CONTENT_TYPE)
                .and_then(|v| v.to_str().ok())
                .map(|ct| ct.contains("application/json"))
                .unwrap_or(false);

            if status.is_success() && is_json {
                let body: serde_json::Value = resp.json().await.unwrap_or_else(|_| json!({}));
                return (StatusCode::OK, Json(ApiEnvelope::ok(body))).into_response();
            }

            // Central Hub explicitly rejected credentials.
            if matches!(
                status,
                StatusCode::BAD_REQUEST | StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN
            ) {
                let body: serde_json::Value = resp.json().await.unwrap_or_else(|_| json!({}));
                return (
                    status,
                    Json(json!({
                        "ok": false,
                        "error": {
                            "code": "NEXUS_AUTH_REJECTED",
                            "message": body.get("error").and_then(|v| v.as_str()).unwrap_or("Authentication failed")
                        }
                    })),
                )
                    .into_response();
            }

            // Hub returned 404/405/5xx or non-JSON (e.g. SPA fallback): try local ERP fallback.
            if let Some(fallback_resp) =
                try_local_fallback_login(&state, identifier, &req.password)
            {
                return fallback_resp;
            }

            (
                StatusCode::UNAUTHORIZED,
                Json(json!({
                    "ok": false,
                    "error": {
                        "code": "NEXUS_HUB_UNAVAILABLE",
                        "message": format!(
                            "Nexus Central Auth returned HTTP {} and local credentials did not match",
                            status.as_u16()
                        )
                    }
                })),
            )
                .into_response()
        }
        Err(err) => {
            if let Some(fallback_resp) =
                try_local_fallback_login(&state, identifier, &req.password)
            {
                return fallback_resp;
            }
            (
                StatusCode::BAD_GATEWAY,
                Json(json!({
                    "ok": false,
                    "error": {
                        "code": "NEXUS_HUB_UNREACHABLE",
                        "message": format!("Unable to reach Nexus Central Auth Hub: {err}")
                    }
                })),
            )
                .into_response()
        }
    }
}
