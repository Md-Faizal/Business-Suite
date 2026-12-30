//! `/api/v1/categories` and `/api/v1/products` REST handlers.

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use erp_catalog::{
    validate_category, validate_product, validate_product_update, CategoryInput, ProductInput,
    ProductUpdate,
};
use erp_shared_kernel::{ApiEnvelope, DomainError, DomainEvent};
use serde_json::json;

use crate::AppState;

pub fn categories_router() -> Router<AppState> {
    Router::new()
        .route("/", get(list_categories).post(create_category))
        .route(
            "/:id",
            axum::routing::get(get_category)
                .put(update_category)
                .delete(delete_category),
        )
}

pub fn products_router() -> Router<AppState> {
    Router::new()
        .route("/", get(list_products).post(create_product))
        .route("/update-mrp", axum::routing::post(update_product_mrp))
        .route(
            "/:id",
            get(get_product).put(update_product).delete(delete_product),
        )
}

async fn update_product_mrp(
    State(state): State<AppState>,
    Json(payload): Json<serde_json::Value>,
) -> Response {
    let product_name = payload
        .get("product_name")
        .or_else(|| payload.get("productName"))
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_string())
        .unwrap_or_default();
    let batch_no = payload
        .get("batch_no")
        .or_else(|| payload.get("batchNo"))
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_string());
    let new_mrp = payload
        .get("mrp")
        .or_else(|| payload.get("new_mrp"))
        .or_else(|| payload.get("newMrp"))
        .and_then(|v| v.as_f64().or_else(|| v.as_str().and_then(|s| s.parse::<f64>().ok())));
    let Some(mrp) = new_mrp else {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "ok": false, "error": DomainError::validation("Valid mrp is required") })),
        )
            .into_response();
    };
    let Ok(conn) = state.db.lock() else {
        return db_error(DomainError::validation("Database lock error"));
    };
    let updated_batches = if let Some(bn) = batch_no.as_deref().filter(|s| !s.is_empty()) {
        conn.execute(
            "UPDATE batches SET mrp = ?1 WHERE LOWER(batch_no) = LOWER(?2)",
            rusqlite::params![mrp, bn],
        )
        .unwrap_or(0)
    } else if !product_name.is_empty() {
        conn.execute(
            "UPDATE batches SET mrp = ?1
             WHERE variant_id IN (
               SELECT v.id FROM variants v
               JOIN products p ON p.id = v.product_id
               WHERE LOWER(p.name) = LOWER(?2)
             )",
            rusqlite::params![mrp, product_name],
        )
        .unwrap_or(0)
    } else {
        0
    };
    (
        StatusCode::OK,
        Json(ApiEnvelope::ok(json!({
            "updated_batches": updated_batches,
            "mrp": mrp,
            "product_name": product_name,
            "batch_no": batch_no,
        }))),
    )
        .into_response()
}

async fn list_categories(State(state): State<AppState>) -> Response {
    match state.db.list_categories() {
        Ok(cats) => (StatusCode::OK, Json(ApiEnvelope::ok(cats))).into_response(),
        Err(err) => db_error(err),
    }
}

async fn create_category(
    State(state): State<AppState>,
    Json(input): Json<CategoryInput>,
) -> Response {
    if let Err(err) = validate_category(&input) {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "ok": false, "error": err })),
        )
            .into_response();
    }
    match state.db.create_category(&input) {
        Ok(cat) => (StatusCode::CREATED, Json(ApiEnvelope::ok(cat))).into_response(),
        Err(err) => db_error(err),
    }
}

async fn get_category(State(state): State<AppState>, Path(id): Path<i64>) -> Response {
    match state.db.get_category(id) {
        Ok(Some(category)) => (StatusCode::OK, Json(ApiEnvelope::ok(category))).into_response(),
        Ok(None) => (
            StatusCode::NOT_FOUND,
            Json(json!({ "ok": false, "error": DomainError::not_found("Category") })),
        )
            .into_response(),
        Err(err) => db_error(err),
    }
}

async fn update_category(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(input): Json<CategoryInput>,
) -> Response {
    if let Err(err) = validate_category(&input) {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "ok": false, "error": err })),
        )
            .into_response();
    }
    match state.db.update_category(id, &input) {
        Ok(Some(category)) => (StatusCode::OK, Json(ApiEnvelope::ok(category))).into_response(),
        Ok(None) => (
            StatusCode::NOT_FOUND,
            Json(json!({ "ok": false, "error": DomainError::not_found("Category") })),
        )
            .into_response(),
        Err(err) => db_error(err),
    }
}

async fn delete_category(State(state): State<AppState>, Path(id): Path<i64>) -> Response {
    match state.db.delete_category(id) {
        Ok(true) => (
            StatusCode::OK,
            Json(json!({ "ok": true, "deleted_id": id })),
        )
            .into_response(),
        Ok(false) => (
            StatusCode::NOT_FOUND,
            Json(json!({ "ok": false, "error": DomainError::not_found("Category") })),
        )
            .into_response(),
        Err(err) => {
            if err.code == "VALIDATION_ERROR" {
                (
                    StatusCode::BAD_REQUEST,
                    Json(json!({ "ok": false, "error": err })),
                )
                    .into_response()
            } else {
                db_error(err)
            }
        }
    }
}

async fn list_products(State(state): State<AppState>) -> Response {
    match state.db.list_products() {
        Ok(products) => (StatusCode::OK, Json(ApiEnvelope::ok(products))).into_response(),
        Err(err) => db_error(err),
    }
}

async fn create_product(
    State(state): State<AppState>,
    Json(input): Json<ProductInput>,
) -> Response {
    if let Err(err) = validate_product(&input) {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "ok": false, "error": err })),
        )
            .into_response();
    }
    match state.db.create_product(&input) {
        Ok(product) => {
            let _ = state.events_tx.send(DomainEvent::ProductStockChanged {
                product_id: product.id.to_string(),
                batch_id: None,
            });
            (StatusCode::CREATED, Json(ApiEnvelope::ok(product))).into_response()
        }
        Err(err) => db_error(err),
    }
}

async fn get_product(State(state): State<AppState>, Path(id): Path<i64>) -> Response {
    match state.db.get_product(id) {
        Ok(Some(product)) => (StatusCode::OK, Json(ApiEnvelope::ok(product))).into_response(),
        Ok(None) => (
            StatusCode::NOT_FOUND,
            Json(json!({ "ok": false, "error": DomainError::not_found("Product") })),
        )
            .into_response(),
        Err(err) => db_error(err),
    }
}

async fn update_product(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(update): Json<ProductUpdate>,
) -> Response {
    if let Err(err) = validate_product_update(&update) {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "ok": false, "error": err })),
        )
            .into_response();
    }
    match state.db.update_product(id, &update) {
        Ok(Some(product)) => {
            let _ = state.events_tx.send(DomainEvent::ProductStockChanged {
                product_id: product.id.to_string(),
                batch_id: None,
            });
            (StatusCode::OK, Json(ApiEnvelope::ok(product))).into_response()
        }
        Ok(None) => (
            StatusCode::NOT_FOUND,
            Json(json!({ "ok": false, "error": DomainError::not_found("Product") })),
        )
            .into_response(),
        Err(err) => db_error(err),
    }
}

async fn delete_product(State(state): State<AppState>, Path(id): Path<i64>) -> Response {
    match state.db.delete_product(id) {
        Ok(true) => {
            let _ = state.events_tx.send(DomainEvent::ProductStockChanged {
                product_id: id.to_string(),
                batch_id: None,
            });
            (
                StatusCode::OK,
                Json(json!({ "ok": true, "deleted_id": id })),
            )
                .into_response()
        }
        Ok(false) => (
            StatusCode::NOT_FOUND,
            Json(json!({ "ok": false, "error": DomainError::not_found("Product") })),
        )
            .into_response(),
        Err(err) => db_error(err),
    }
}

fn db_error(err: DomainError) -> Response {
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        Json(json!({ "ok": false, "error": err })),
    )
        .into_response()
}
