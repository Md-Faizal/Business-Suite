//! Nexus Central Auth bridge (`POST /api/v1/auth/nexus/login`, `GET /api/v1/auth/nexus/status`).
//! Mirrors `services/api/departments/auth/engine/nexus-auth-gateway.js` WITHOUT hard-coded fallback secrets.

use std::time::Duration;

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use erp_shared_kernel::ApiEnvelope;
use serde::Deserialize;
use serde_json::json;

use crate::AppState;

#[derive(Deserialize)]
pub struct NexusLoginRequest {
    pub identifier: String,
    pub password: String,
    pub device_name: Option<String>,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/status", get(nexus_status))
        .route("/login", post(nexus_login))
        .route("/logout", post(nexus_logout))
        .route("/google/config", get(google_config_stub))
        .route(
            "/webauthn/authentication-options",
            get(webauthn_options_stub),
        )
}

async fn nexus_logout() -> Response {
    (
        StatusCode::OK,
        Json(ApiEnvelope::ok(json!({ "logged_out": true }))),
    )
        .into_response()
}

async fn google_config_stub() -> Response {
    (
        StatusCode::OK,
        Json(json!({ "ok": true, "success": true, "enabled": false, "clientId": null })),
    )
        .into_response()
}

async fn webauthn_options_stub() -> Response {
    (
        StatusCode::OK,
        Json(json!({ "ok": true, "success": true, "enabled": false, "options": null })),
    )
        .into_response()
}

async fn nexus_status(State(state): State<AppState>) -> Response {
    (
        StatusCode::OK,
        Json(ApiEnvelope::ok(json!({
            "auth_provider": "nexus-central-auth",
            "hub_url": state.config.nexus_auth_hub_url,
            "app_id": state.config.nexus_app_id,
            "internal_key_configured": state.config.nexus_internal_key.is_some(),
        }))),
    )
        .into_response()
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
        "device_name": req.device_name.as_deref().unwrap_or("ERP+CRM Client"),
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
            let body: serde_json::Value = resp.json().await.unwrap_or_else(|_| json!({}));
            if status.is_success() {
                (StatusCode::OK, Json(ApiEnvelope::ok(body))).into_response()
            } else {
                (
                    status,
                    Json(json!({
                        "ok": false,
                        "error": {
                            "code": "NEXUS_AUTH_REJECTED",
                            "message": body.get("error").and_then(|v| v.as_str()).unwrap_or("Authentication failed")
                        }
                    })),
                )
                    .into_response()
            }
        }
        Err(err) => (
            StatusCode::BAD_GATEWAY,
            Json(json!({
                "ok": false,
                "error": {
                    "code": "NEXUS_HUB_UNREACHABLE",
                    "message": format!("Unable to reach Nexus Central Auth Hub: {err}")
                }
            })),
        )
            .into_response(),
    }
}
