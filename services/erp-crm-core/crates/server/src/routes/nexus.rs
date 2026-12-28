//! Nexus Central Auth proxy mounted at `/api/v1/auth/nexus/*`.
//! Strictly delegates ALL authentication to `NEXUS_AUTH_HUB_URL` (default: `https://auth.faizal.uk/api/auth`).
//! Zero local DB fallback: login either succeeds via Nexus Central Auth or fails cleanly.

use std::time::Duration;

use axum::extract::{Path as AxumPath, Query, State};
use axum::http::{header, HeaderMap, Method, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post};
use axum::{Json, Router};
use erp_shared_kernel::ApiEnvelope;
use serde::Deserialize;
use serde_json::{json, Value};

use crate::AppState;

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
        .route("/activity", get(nexus_activity))
        .route(
            "/sessions",
            get(nexus_list_sessions).delete(nexus_revoke_all_sessions),
        )
        .route("/sessions/:id", delete(nexus_revoke_session))
        .route("/security-questions", get(nexus_get_security_questions))
        .route(
            "/security-questions/setup",
            post(nexus_setup_security_question),
        )
        .route(
            "/security-questions/recover",
            post(nexus_recover_security_question),
        )
        .route(
            "/webauthn/credentials",
            get(nexus_webauthn_list_credentials),
        )
        .route(
            "/webauthn/credentials/:id",
            delete(nexus_webauthn_delete_credential),
        )
        .route(
            "/webauthn/registration-options",
            get(nexus_webauthn_registration_options),
        )
        .route(
            "/webauthn/registration-verify",
            post(nexus_webauthn_registration_verify),
        )
        .route(
            "/webauthn/authentication-options",
            get(nexus_webauthn_authentication_options),
        )
        .route(
            "/webauthn/authentication-verify",
            post(nexus_webauthn_authentication_verify),
        )
        .route("/pin/setup", post(nexus_pin_setup))
        .route("/pin/verify", post(nexus_pin_verify))
        .route("/pin/update", post(nexus_pin_update))
        .route("/google", post(nexus_google_login))
        .route("/google/config", get(google_config))
}

fn http_client() -> Result<reqwest::Client, Response> {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .build()
        .map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({
                    "ok": false,
                    "error": { "code": "HTTP_CLIENT_ERROR", "message": e.to_string() }
                })),
            )
                .into_response()
        })
}

fn build_upstream_request(
    client: &reqwest::Client,
    state: &AppState,
    method: Method,
    path: &str,
    headers: &HeaderMap,
) -> reqwest::RequestBuilder {
    let url = format!("{}{}", state.config.nexus_auth_hub_url, path);
    let mut req = client
        .request(method, url)
        .header("X-Client-App", "erp-crm-core");

    if let Some(auth) = headers.get(header::AUTHORIZATION) {
        req = req.header(header::AUTHORIZATION, auth);
    }
    if let Some(cookie) = headers.get(header::COOKIE) {
        req = req.header(header::COOKIE, cookie);
    }
    if let Some(ua) = headers.get(header::USER_AGENT) {
        req = req.header(header::USER_AGENT, ua);
    }
    // Forward browser Origin (or reconstruct from X-Forwarded-Proto + Host on same-origin GET)
    // so WebAuthn stores and verifies the actual rpId/origin (e.g. https://mac.faizal.uk).
    if let Some(origin) = resolve_forwarded_origin(headers) {
        req = req.header(header::ORIGIN, origin);
    }
    if let Some(key) = state.config.nexus_internal_key.as_deref() {
        req = req.header("x-nexus-internal-key", key);
    }
    req
}

async fn forward_to_hub(
    state: &AppState,
    method: Method,
    path: &str,
    headers: &HeaderMap,
    body: Option<Value>,
) -> Response {
    let client = match http_client() {
        Ok(c) => c,
        Err(resp) => return resp,
    };

    let mut req = build_upstream_request(&client, state, method, path, headers);
    if let Some(json_body) = body {
        req = req.json(&json_body);
    }

    match req.send().await {
        Ok(resp) => {
            let status = StatusCode::from_u16(resp.status().as_u16())
                .unwrap_or(StatusCode::BAD_GATEWAY);
            let is_json = resp
                .headers()
                .get(header::CONTENT_TYPE)
                .and_then(|v| v.to_str().ok())
                .map(|ct| ct.contains("application/json"))
                .unwrap_or(false);

            if !is_json {
                return (
                    StatusCode::BAD_GATEWAY,
                    Json(json!({
                        "ok": false,
                        "error": {
                            "code": "NEXUS_NON_JSON_RESPONSE",
                            "message": format!("Nexus Auth returned non-JSON response (HTTP {})", status.as_u16())
                        }
                    })),
                )
                    .into_response();
            }

            let data: Value = resp.json().await.unwrap_or_else(|_| json!({}));
            if status.is_success() {
                (StatusCode::OK, Json(ApiEnvelope::ok(data))).into_response()
            } else {
                let message = data
                    .get("error")
                    .and_then(|v| v.as_str())
                    .or_else(|| data.get("message").and_then(|v| v.as_str()))
                    .unwrap_or("Nexus Auth request failed");
                (
                    status,
                    Json(json!({
                        "ok": false,
                        "error": {
                            "code": "NEXUS_AUTH_ERROR",
                            "message": message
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

async fn nexus_status(State(state): State<AppState>) -> Response {
    (
        StatusCode::OK,
        Json(ApiEnvelope::ok(json!({
            "auth_provider": "nexus-central-auth",
            "hub_url": state.config.nexus_auth_hub_url,
            "app_id": state.config.nexus_app_id,
            "internal_key_configured": state.config.nexus_internal_key.is_some(),
            "local_fallback_available": false,
        }))),
    )
        .into_response()
}

async fn nexus_login(
    State(state): State<AppState>,
    headers: HeaderMap,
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

    // Exact contract expected by standalone `nexus-auth` (`POST /api/auth/login`):
    // { identifier, password, device_name }
    let payload = json!({
        "identifier": identifier,
        "password": req.password,
        "device_name": req.device_name.as_deref().unwrap_or("MacOS Web Desktop"),
    });

    let client = match http_client() {
        Ok(c) => c,
        Err(resp) => return resp,
    };

    let req_builder = build_upstream_request(&client, &state, Method::POST, "/login", &headers)
        .json(&payload);

    match req_builder.send().await {
        Ok(resp) => {
            let status = StatusCode::from_u16(resp.status().as_u16())
                .unwrap_or(StatusCode::BAD_GATEWAY);
            let is_json = resp
                .headers()
                .get(header::CONTENT_TYPE)
                .and_then(|v| v.to_str().ok())
                .map(|ct| ct.contains("application/json"))
                .unwrap_or(false);

            if !is_json {
                return (
                    StatusCode::BAD_GATEWAY,
                    Json(json!({
                        "ok": false,
                        "error": {
                            "code": "NEXUS_NON_JSON_RESPONSE",
                            "message": format!("Nexus Auth returned non-JSON response (HTTP {})", status.as_u16())
                        }
                    })),
                )
                    .into_response();
            }

            let body: Value = resp.json().await.unwrap_or_else(|_| json!({}));
            if status.is_success() && body.get("success").and_then(|v| v.as_bool()).unwrap_or(true)
            {
                let token = body
                    .get("token")
                    .or_else(|| body.get("access_token"))
                    .cloned()
                    .unwrap_or(Value::Null);
                let user = body.get("user").cloned().unwrap_or(Value::Null);
                let role = user.get("role").cloned().unwrap_or(Value::Null);
                (
                    StatusCode::OK,
                    Json(ApiEnvelope::ok(json!({
                        "success": true,
                        "access_token": token,
                        "token": token,
                        "token_type": "Bearer",
                        "role": role,
                        "user": user,
                        "auth_source": "nexus-central-auth",
                    }))),
                )
                    .into_response()
            } else {
                let message = body
                    .get("error")
                    .and_then(|v| v.as_str())
                    .unwrap_or("Authentication failed");
                (
                    if status.is_success() {
                        StatusCode::UNAUTHORIZED
                    } else {
                        status
                    },
                    Json(json!({
                        "ok": false,
                        "error": {
                            "code": "NEXUS_AUTH_REJECTED",
                            "message": message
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

async fn nexus_logout(State(state): State<AppState>, headers: HeaderMap) -> Response {
    forward_to_hub(&state, Method::POST, "/logout", &headers, None).await
}

async fn nexus_me(State(state): State<AppState>, headers: HeaderMap) -> Response {
    forward_to_hub(&state, Method::GET, "/me", &headers, None).await
}

async fn nexus_activity(State(state): State<AppState>, headers: HeaderMap) -> Response {
    forward_to_hub(&state, Method::GET, "/activity", &headers, None).await
}

async fn nexus_list_sessions(State(state): State<AppState>, headers: HeaderMap) -> Response {
    forward_to_hub(&state, Method::GET, "/sessions", &headers, None).await
}

async fn nexus_revoke_all_sessions(State(state): State<AppState>, headers: HeaderMap) -> Response {
    forward_to_hub(&state, Method::DELETE, "/sessions", &headers, None).await
}

async fn nexus_revoke_session(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath(id): AxumPath<String>,
) -> Response {
    forward_to_hub(
        &state,
        Method::DELETE,
        &format!("/sessions/{id}"),
        &headers,
        None,
    )
    .await
}

async fn nexus_get_security_questions(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Response {
    forward_to_hub(&state, Method::GET, "/security-questions", &headers, None).await
}

async fn nexus_setup_security_question(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Response {
    forward_to_hub(
        &state,
        Method::POST,
        "/security-questions/setup",
        &headers,
        Some(body),
    )
    .await
}

async fn nexus_recover_security_question(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Response {
    forward_to_hub(
        &state,
        Method::POST,
        "/security-questions/recover",
        &headers,
        Some(body),
    )
    .await
}

async fn nexus_webauthn_list_credentials(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Response {
    forward_to_hub(&state, Method::GET, "/webauthn/credentials", &headers, None).await
}

async fn nexus_webauthn_delete_credential(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath(id): AxumPath<String>,
) -> Response {
    forward_to_hub(
        &state,
        Method::DELETE,
        &format!("/webauthn/credentials/{id}"),
        &headers,
        None,
    )
    .await
}

async fn nexus_webauthn_registration_options(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Response {
    forward_to_hub(
        &state,
        Method::GET,
        "/webauthn/registration-options",
        &headers,
        None,
    )
    .await
}

async fn nexus_webauthn_registration_verify(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Response {
    forward_to_hub(
        &state,
        Method::POST,
        "/webauthn/registration-verify",
        &headers,
        Some(body),
    )
    .await
}

async fn nexus_webauthn_authentication_options(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(params): Query<std::collections::HashMap<String, String>>,
) -> Response {
    let qs = match params.get("identifier") {
        Some(id) if !id.trim().is_empty() => format!("?identifier={}", id.trim()),
        _ => String::new(),
    };
    forward_to_hub(
        &state,
        Method::GET,
        &format!("/webauthn/authentication-options{qs}"),
        &headers,
        None,
    )
    .await
}

async fn nexus_webauthn_authentication_verify(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Response {
    forward_to_hub(
        &state,
        Method::POST,
        "/webauthn/authentication-verify",
        &headers,
        Some(body),
    )
    .await
}

async fn nexus_pin_setup(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Response {
    forward_to_hub(&state, Method::POST, "/pin/setup", &headers, Some(body)).await
}

async fn nexus_pin_verify(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Response {
    forward_to_hub(&state, Method::POST, "/pin/verify", &headers, Some(body)).await
}

async fn nexus_pin_update(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Response {
    forward_to_hub(&state, Method::POST, "/pin/update", &headers, Some(body)).await
}

async fn nexus_google_login(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Response {
    forward_to_hub(&state, Method::POST, "/google", &headers, Some(body)).await
}

const DEFAULT_GOOGLE_CLIENT_ID: &str =
    "540487611333-t0i54c3b0k07nuoaljkdr68otst89se5.apps.googleusercontent.com";

async fn google_config() -> Response {
    let client_id = std::env::var("GOOGLE_CLIENT_ID")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| DEFAULT_GOOGLE_CLIENT_ID.to_string());
    (
        StatusCode::OK,
        Json(ApiEnvelope::ok(json!({
            "enabled": true,
            "clientId": client_id,
        }))),
    )
        .into_response()
}

fn resolve_forwarded_origin(headers: &HeaderMap) -> Option<String> {
    if let Some(origin) = headers.get(header::ORIGIN).and_then(|v| v.to_str().ok()) {
        let trimmed = origin.trim();
        if !trimmed.is_empty() {
            return Some(trimmed.to_string());
        }
    }
    let host = headers.get(header::HOST).and_then(|v| v.to_str().ok())?;
    let proto = headers
        .get("x-forwarded-proto")
        .and_then(|v| v.to_str().ok())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| {
            if host.starts_with("localhost") || host.starts_with("127.0.0.1") {
                "http"
            } else {
                "https"
            }
        });
    Some(format!("{proto}://{host}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::HeaderValue;

    #[test]
    fn resolves_origin_from_header_or_forwarded_proto_host() {
        let mut h = HeaderMap::new();
        h.insert(header::ORIGIN, HeaderValue::from_static("https://mac.faizal.uk"));
        assert_eq!(resolve_forwarded_origin(&h).as_deref(), Some("https://mac.faizal.uk"));

        let mut h2 = HeaderMap::new();
        h2.insert(header::HOST, HeaderValue::from_static("mac.faizal.uk"));
        h2.insert("x-forwarded-proto", HeaderValue::from_static("https"));
        assert_eq!(resolve_forwarded_origin(&h2).as_deref(), Some("https://mac.faizal.uk"));

        let mut h3 = HeaderMap::new();
        h3.insert(header::HOST, HeaderValue::from_static("localhost:5173"));
        assert_eq!(resolve_forwarded_origin(&h3).as_deref(), Some("http://localhost:5173"));
    }
}
