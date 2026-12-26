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
    Router::new().route("/", get(list_settings).put(upsert_setting))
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

async fn upsert_setting(
    State(state): State<AppState>,
    Json(input): Json<SettingInput>,
) -> Response {
    if let Err(err) = validate_setting(&input) {
        return (StatusCode::BAD_REQUEST, Json(json!({ "ok": false, "error": err })))
            .into_response();
    }
    match state.db.upsert_setting(&input) {
        Ok(item) => (StatusCode::OK, Json(ApiEnvelope::ok(item))).into_response(),
        Err(err) => err_resp(err),
    }
}

fn err_resp(err: DomainError) -> Response {
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        Json(json!({ "ok": false, "error": err })),
    )
        .into_response()
}
