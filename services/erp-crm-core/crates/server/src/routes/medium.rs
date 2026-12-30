//! Medium-priority ERP+CRM routes:
//! - `/api/v1/manufacturing/raw-materials`
//! - `/api/v1/directory/staff`
//! - `/api/v1/settings` (business-only; shell/Docker keys rejected)

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use erp_directory::{validate_staff_member, StaffMemberInput};
use erp_manufacturing::{validate_raw_material, RawMaterialInput};
use erp_settings::{validate_setting, SettingInput};
use erp_shared_kernel::{ApiEnvelope, DomainError};
use serde_json::json;

use crate::AppState;

pub fn manufacturing_router() -> Router<AppState> {
    Router::new().route("/raw-materials", get(list_raw_materials).post(create_raw_material))
}

pub fn directory_router() -> Router<AppState> {
    Router::new().route("/staff", get(list_staff).post(create_staff))
}

pub fn settings_router() -> Router<AppState> {
    Router::new().route("/", get(list_settings).put(upsert_settings).post(upsert_settings))
}

async fn list_raw_materials(State(state): State<AppState>) -> Response {
    match state.db.list_raw_materials() {
        Ok(items) => (StatusCode::OK, Json(ApiEnvelope::ok(items))).into_response(),
        Err(err) => err_resp(err),
    }
}

async fn create_raw_material(
    State(state): State<AppState>,
    Json(input): Json<RawMaterialInput>,
) -> Response {
    if let Err(err) = validate_raw_material(&input) {
        return (StatusCode::BAD_REQUEST, Json(json!({ "ok": false, "error": err })))
            .into_response();
    }
    match state.db.create_raw_material(&input) {
        Ok(item) => (StatusCode::CREATED, Json(ApiEnvelope::ok(item))).into_response(),
        Err(err) => err_resp(err),
    }
}

async fn list_staff(State(state): State<AppState>) -> Response {
    match state.db.list_staff() {
        Ok(items) => (StatusCode::OK, Json(ApiEnvelope::ok(items))).into_response(),
        Err(err) => err_resp(err),
    }
}

async fn create_staff(
    State(state): State<AppState>,
    Json(input): Json<StaffMemberInput>,
) -> Response {
    if let Err(err) = validate_staff_member(&input) {
        return (StatusCode::BAD_REQUEST, Json(json!({ "ok": false, "error": err })))
            .into_response();
    }
    match state.db.create_staff(&input) {
        Ok(item) => (StatusCode::CREATED, Json(ApiEnvelope::ok(item))).into_response(),
        Err(err) => err_resp(err),
    }
}

async fn list_settings(State(state): State<AppState>) -> Response {
    match state.db.list_settings() {
        Ok(items) => (StatusCode::OK, Json(ApiEnvelope::ok(items))).into_response(),
        Err(err) => err_resp(err),
    }
}

async fn upsert_settings(
    State(state): State<AppState>,
    Json(payload): Json<serde_json::Value>,
) -> Response {
    // 1. Canonical single-setting payload: { setting_key, setting_value, setting_type? }
    if payload.get("setting_key").is_some() {
        let input: SettingInput = match serde_json::from_value(payload) {
            Ok(i) => i,
            Err(e) => {
                return (
                    StatusCode::BAD_REQUEST,
                    Json(json!({ "ok": false, "error": DomainError::validation(e.to_string()) })),
                )
                    .into_response();
            }
        };
        if let Err(err) = validate_setting(&input) {
            return (StatusCode::BAD_REQUEST, Json(json!({ "ok": false, "error": err })))
                .into_response();
        }
        return match state.db.upsert_setting(&input) {
            Ok(item) => (StatusCode::OK, Json(ApiEnvelope::ok(item))).into_response(),
            Err(err) => err_resp(err),
        };
    }

    // 2. Batch settings map: { settings: { key: value, ... } } or flat { key: value, ... }
    let map_opt = payload
        .get("settings")
        .and_then(|v| v.as_object())
        .or_else(|| payload.as_object());

    let Some(map) = map_opt else {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "ok": false, "error": DomainError::validation("Expected setting_key/setting_value or settings object") })),
        )
            .into_response();
    };

    let mut updated = Vec::new();
    let mut skipped_shell_keys = Vec::new();
    for (k, v) in map {
        let setting_type = match v {
            serde_json::Value::Bool(_) => "boolean",
            serde_json::Value::Number(_) => "number",
            serde_json::Value::Object(_) | serde_json::Value::Array(_) => "json",
            _ => "string",
        };
        let setting_value = match v {
            serde_json::Value::String(s) => s.clone(),
            other => other.to_string(),
        };
        let input = SettingInput {
            setting_key: k.clone(),
            setting_value,
            setting_type: Some(setting_type.to_string()),
        };
        if validate_setting(&input).is_err() {
            skipped_shell_keys.push(k.clone());
            continue;
        }
        match state.db.upsert_setting(&input) {
            Ok(item) => updated.push(item),
            Err(err) => return err_resp(err),
        }
    }

    (
        StatusCode::OK,
        Json(ApiEnvelope::ok(json!({
            "updated": updated,
            "skipped_shell_keys": skipped_shell_keys
        }))),
    )
        .into_response()
}

fn err_resp(err: DomainError) -> Response {
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        Json(json!({ "ok": false, "error": err })),
    )
        .into_response()
}
