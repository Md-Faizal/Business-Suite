//! `/api/v1/analytics` read-only executive KPI routes.

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use erp_shared_kernel::ApiEnvelope;
use serde_json::json;

use crate::AppState;

pub fn router() -> Router<AppState> {
    Router::new().route("/summary", get(summary))
}

async fn summary(State(state): State<AppState>) -> Response {
    match state.db.get_analytics_summary() {
        Ok(kpi) => (StatusCode::OK, Json(ApiEnvelope::ok(kpi))).into_response(),
        Err(err) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "ok": false, "error": err })),
        )
            .into_response(),
    }
}
