#![recursion_limit = "256"]
//! Headless Axum `/api/v1/*` server for the ERP+CRM modular monolith.

mod auth;
mod config;
mod db;
mod rate_limit;
mod routes;
mod seed;
mod turso;

use std::convert::Infallible;
use std::net::SocketAddr;
use std::sync::Arc;

use axum::extract::State;
use axum::http::{header, HeaderValue, Method};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::routing::get;
use axum::{Json, Router};
use config::AppConfig;
use db::Database;
use erp_shared_kernel::{ApiEnvelope, DomainEvent, API_VERSION};
use rate_limit::RateLimiter;
use serde::Serialize;
use tokio::sync::broadcast;
use tower_http::compression::CompressionLayer;
use tower_http::cors::{AllowOrigin, CorsLayer};
use tower_http::trace::TraceLayer;

#[derive(Clone)]
pub struct AppState {
    pub config: Arc<AppConfig>,
    pub db: Database,
    pub events_tx: broadcast::Sender<DomainEvent>,
}

#[derive(Serialize)]
struct HealthPayload {
    status: &'static str,
    service: &'static str,
    api_version: &'static str,
    db_engine: &'static str,
    offline_wasm_ready: bool,
}

#[derive(Serialize)]
struct MetaPayload {
    service: &'static str,
    version: &'static str,
    api_version: &'static str,
    auth_provider: &'static str,
    db_mode: &'static str,
    modules: &'static [&'static str],
    excluded_from_core: &'static [&'static str],
}

fn read_node_name() -> String {
    std::env::var("NODE_NAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .or_else(|| {
            std::fs::read_to_string("/etc/hostname")
                .ok()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
        })
        .unwrap_or_else(|| "unknown".to_string())
}

fn read_load_1m() -> f64 {
    std::fs::read_to_string("/proc/loadavg")
        .ok()
        .and_then(|s| s.split_whitespace().next()?.parse::<f64>().ok())
        .map(|v| (v * 100.0).round() / 100.0)
        .unwrap_or(0.0)
}

fn read_ram_used_pct() -> u64 {
    let Ok(meminfo) = std::fs::read_to_string("/proc/meminfo") else {
        return 0;
    };
    let mut total_kb = 0u64;
    let mut avail_kb = 0u64;
    for line in meminfo.lines() {
        if let Some(rest) = line.strip_prefix("MemTotal:") {
            total_kb = rest.split_whitespace().next().and_then(|v| v.parse().ok()).unwrap_or(0);
        } else if let Some(rest) = line.strip_prefix("MemAvailable:") {
            avail_kb = rest.split_whitespace().next().and_then(|v| v.parse().ok()).unwrap_or(0);
        }
    }
    if total_kb == 0 {
        return 0;
    }
    total_kb.saturating_sub(avail_kb).saturating_mul(100) / total_kb
}

async fn health() -> Json<serde_json::Value> {
    let load_1m = read_load_1m();
    let ram_used_pct = read_ram_used_pct();
    let node = read_node_name();
    Json(serde_json::json!({
        "ok": true,
        "healthy": true,
        "status": "healthy",
        "service": "erp-crm-core",
        "node": node,
        "load_1m": load_1m,
        "ram_used_pct": ram_used_pct,
        "data": HealthPayload {
            status: "ok",
            service: "erp-crm-core",
            api_version: API_VERSION,
            db_engine: "sqlite-turso-compatible",
            offline_wasm_ready: true,
        }
    }))
}

async fn meta(State(state): State<AppState>) -> Json<ApiEnvelope<MetaPayload>> {
    let db_mode = if state.config.turso_database_url.starts_with("libsql://") {
        "turso-remote-or-replica"
    } else {
        "sqlite-local-wal"
    };
    Json(ApiEnvelope::ok(MetaPayload {
        service: "erp-crm-core",
        version: env!("CARGO_PKG_VERSION"),
        api_version: API_VERSION,
        auth_provider: "nexus-central-auth",
        db_mode,
        modules: &[
            "auth",
            "crm",
            "catalog",
            "billing",
            "manufacturing",
            "directory",
            "analytics",
            "settings",
            "documents",
        ],
        excluded_from_core: &[
            "shell-macos",
            "notes",
            "calendar",
            "cloud-storage",
            "suggestions",
        ],
    }))
}

async fn events_sse(
    State(state): State<AppState>,
) -> Sse<impl futures_core::Stream<Item = Result<Event, Infallible>>> {
    let mut rx = state.events_tx.subscribe();
    let (tx, mpsc_rx) = tokio::sync::mpsc::channel(32);
    tokio::spawn(async move {
        while let Ok(evt) = rx.recv().await {
            let data = serde_json::to_string(&evt).unwrap_or_default();
            if tx.send(Ok(Event::default().data(data))).await.is_err() {
                break;
            }
        }
    });
    struct ChannelStream<T>(tokio::sync::mpsc::Receiver<T>);
    impl<T> futures_core::Stream for ChannelStream<T> {
        type Item = T;
        fn poll_next(
            mut self: std::pin::Pin<&mut Self>,
            cx: &mut std::task::Context<'_>,
        ) -> std::task::Poll<Option<Self::Item>> {
            self.0.poll_recv(cx)
        }
    }
    Sse::new(ChannelStream(mpsc_rx)).keep_alive(KeepAlive::default())
}

fn build_cors_layer(origins: &[String]) -> CorsLayer {
    let allowed: Vec<HeaderValue> = origins
        .iter()
        .filter_map(|o| HeaderValue::from_str(o).ok())
        .collect();
    CorsLayer::new()
        .allow_origin(AllowOrigin::list(allowed))
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PUT,
            Method::PATCH,
            Method::DELETE,
            Method::OPTIONS,
        ])
        .allow_headers([header::AUTHORIZATION, header::CONTENT_TYPE, header::ACCEPT])
        .allow_credentials(true)
}

fn build_router(state: AppState) -> Router {
    let auth_limiter = RateLimiter::new(state.config.auth_rpm);
    let cors_layer = build_cors_layer(&state.config.cors_origins);

    let protected_v1 = Router::new()
        .route("/events", get(events_sse))
        .nest("/auth", routes::auth::protected_router())
        .nest("/contacts", routes::contacts::router())
        .nest("/categories", routes::catalog::categories_router())
        .nest("/products", routes::catalog::products_router())
        .nest("/invoices", routes::billing::invoices_router())
        .nest("/payments", routes::billing::payments_router())
        .nest("/billing", routes::billing::billing_ledger_router())
        .nest("/analytics", routes::analytics::router())
        .nest("/manufacturing", routes::medium::manufacturing_router())
        .nest("/directory", routes::medium::directory_router())
        .nest("/settings", routes::medium::settings_router())
        .merge(routes::subresources::router())
        .merge(routes::documents::router())
        .merge(routes::advanced::router())
        .merge(routes::parity::protected_router())
        .merge(routes::final_parity::protected_router())
        .route_layer(axum::middleware::from_fn_with_state(
            state.clone(),
            auth::require_auth_if_configured,
        ));

    let rate_limited_auth = Router::new()
        .nest("/auth", routes::auth::public_router())
        .nest("/auth/nexus", routes::nexus::router())
        .route_layer(axum::middleware::from_fn_with_state(
            auth_limiter,
            rate_limit::middleware,
        ));

    let api_v1 = Router::new()
        .route("/health", get(health))
        .route("/meta", get(meta))
        .route("/openapi.json", get(routes::openapi::openapi_json))
        .merge(rate_limited_auth)
        .merge(routes::parity::public_router())
        .merge(routes::final_parity::public_router())
        .merge(protected_v1);

    Router::new()
        .route("/health", get(health))
        .nest("/api/v1", api_v1)
        .layer(CompressionLayer::new())
        .layer(cors_layer)
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "erp_server=info,tower_http=info".into()),
        )
        .init();

    let config = match AppConfig::from_env() {
        Ok(cfg) => Arc::new(cfg),
        Err(err) => {
            tracing::error!(error = %err, "Startup configuration validation failed");
            std::process::exit(1);
        }
    };

    let db = match Database::open(&config.turso_database_url) {
        Ok(db) => db,
        Err(err) => {
            tracing::error!(error = %err, "Database initialization failed");
            std::process::exit(1);
        }
    };

    if std::env::var("ERP_AUTO_SEED")
        .map(|v| v.eq_ignore_ascii_case("true") || v == "1")
        .unwrap_or(false)
    {
        match seed::seed_defaults(&db) {
            Ok(report) => tracing::info!(?report, "Auto-seeded default setup data"),
            Err(err) => tracing::warn!(error = ?err, "Auto-seed encountered an error"),
        }
    }

    let (events_tx, _) = broadcast::channel(256);
    let state = AppState {
        config: config.clone(),
        db,
        events_tx,
    };
    let app = build_router(state);

    let addr: SocketAddr = format!("{}:{}", config.host, config.port)
        .parse()
        .expect("valid bind address");
    tracing::info!(%addr, env = %config.env_name, "Starting headless erp-crm-core server");

    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .expect("bind TCP listener");
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await
        .expect("serve HTTP");
}

async fn shutdown_signal() {
    let _ = tokio::signal::ctrl_c().await;
    tracing::info!("Shutdown signal received, draining connections");
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use http_body_util::BodyExt;
    use tower::ServiceExt;

    fn test_state() -> AppState {
        let (events_tx, _) = broadcast::channel(16);
        let db = Database::open("file::memory:").expect("in-memory sqlite db");
        AppState {
            config: Arc::new(AppConfig {
                host: "127.0.0.1".to_string(),
                port: 0,
                env_name: "test".to_string(),
                turso_database_url: "file::memory:".to_string(),
                turso_auth_token: None,
                jwt_secret: None,
                nexus_auth_hub_url: "https://auth.faizal.uk/api/auth".to_string(),
                nexus_internal_key: None,
                nexus_app_id: "app_erp_crm_core".to_string(),
                turso_local_replica_path: None,
                turso_sync_interval_secs: 10,
                cors_origins: vec![
                    "https://mac.faizal.uk".to_string(),
                    "https://uca.faizal.uk".to_string(),
                ],
                auth_rpm: 20,
                webhook_rpm: 60,
            }),
            db,
            events_tx,
        }
    }

    #[tokio::test]
    async fn auth_middleware_blocks_unauthenticated_and_allows_valid_jwt() {
        let (events_tx, _) = broadcast::channel(16);
        let db = Database::open("file::memory:").expect("in-memory sqlite db");
        let secret = "integration-test-jwt-secret";
        let state = AppState {
            config: Arc::new(AppConfig {
                host: "127.0.0.1".to_string(),
                port: 0,
                env_name: "test".to_string(),
                turso_database_url: "file::memory:".to_string(),
                turso_auth_token: None,
                jwt_secret: Some(secret.to_string()),
                nexus_auth_hub_url: "https://auth.faizal.uk/api/auth".to_string(),
                nexus_internal_key: None,
                nexus_app_id: "app_erp_crm_core".to_string(),
                turso_local_replica_path: None,
                turso_sync_interval_secs: 10,
                cors_origins: vec![
                    "https://mac.faizal.uk".to_string(),
                    "https://uca.faizal.uk".to_string(),
                ],
                auth_rpm: 20,
                webhook_rpm: 60,
            }),
            db,
            events_tx,
        };
        let app = build_router(state);

        // Missing token -> 401
        let unauth = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/contacts")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(unauth.status(), StatusCode::UNAUTHORIZED);

        // Valid Bearer token -> 200
        let exp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs()
            + 3600;
        let token = auth::sign_jwt(
            &auth::AuthClaims {
                sub: "owner-1".to_string(),
                role: "owner".to_string(),
                exp,
            },
            secret,
        );
        let authed = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/contacts")
                    .header("authorization", format!("Bearer {token}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(authed.status(), StatusCode::OK);

        // OpenAPI spec stays publicly accessible -> 200
        let oas = app
            .oneshot(
                Request::builder()
                    .uri("/api/v1/openapi.json")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(oas.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn api_v1_health_returns_ok_envelope() {
        let app = build_router(test_state());
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/api/v1/health")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::OK);
        let body = response.into_body().collect().await.unwrap().to_bytes();
        let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(json["ok"], true);
        assert_eq!(json["data"]["service"], "erp-crm-core");
        assert_eq!(json["data"]["db_engine"], "sqlite-turso-compatible");
    }

    #[tokio::test]
    async fn api_v1_meta_excludes_shell_and_workspace_apps() {
        let app = build_router(test_state());
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/api/v1/meta")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::OK);
        let body = response.into_body().collect().await.unwrap().to_bytes();
        let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
        let excluded = json["data"]["excluded_from_core"].as_array().unwrap();
        assert!(excluded.iter().any(|v| v == "shell-macos"));
        assert!(excluded.iter().any(|v| v == "notes"));
    }

    #[tokio::test]
    async fn api_v1_contacts_crud_roundtrip() {
        let app = build_router(test_state());

        // Create
        let create_resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/contacts")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        r#"{"name":"Acme Pharma","email":"ops@acme.example","phone":"+91-9999999999"}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(create_resp.status(), StatusCode::CREATED);
        let created_bytes = create_resp.into_body().collect().await.unwrap().to_bytes();
        let created: serde_json::Value = serde_json::from_slice(&created_bytes).unwrap();
        let id = created["data"]["id"].as_i64().unwrap();
        assert_eq!(created["data"]["name"], "Acme Pharma");

        // List
        let list_resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/contacts")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(list_resp.status(), StatusCode::OK);
        let list_bytes = list_resp.into_body().collect().await.unwrap().to_bytes();
        let list: serde_json::Value = serde_json::from_slice(&list_bytes).unwrap();
        assert_eq!(list["data"].as_array().unwrap().len(), 1);

        // Update
        let update_resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("PUT")
                    .uri(format!("/api/v1/contacts/{id}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        r#"{"name":"Acme Labs Pvt Ltd","active":"ACTIVE"}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(update_resp.status(), StatusCode::OK);
        let updated_bytes = update_resp.into_body().collect().await.unwrap().to_bytes();
        let updated: serde_json::Value = serde_json::from_slice(&updated_bytes).unwrap();
        assert_eq!(updated["data"]["name"], "Acme Labs Pvt Ltd");
        assert_eq!(updated["data"]["active"], "ACTIVE");

        // Delete
        let del_resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("DELETE")
                    .uri(format!("/api/v1/contacts/{id}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(del_resp.status(), StatusCode::OK);

        // Verify 404 after delete
        let get_after = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri(format!("/api/v1/contacts/{id}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(get_after.status(), StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn api_v1_catalog_crud_roundtrip() {
        let app = build_router(test_state());

        // Create category
        let cat_resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/categories")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        r#"{"name":"Churna","english_meaning":"Powder"}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(cat_resp.status(), StatusCode::CREATED);
        let cat_bytes = cat_resp.into_body().collect().await.unwrap().to_bytes();
        let cat: serde_json::Value = serde_json::from_slice(&cat_bytes).unwrap();
        let cat_id = cat["data"]["id"].as_i64().unwrap();

        // Create product referencing category
        let prod_resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/products")
                    .header("content-type", "application/json")
                    .body(Body::from(format!(
                        r#"{{"name":"Triphala Churna","category_id":{cat_id},"hsn_code":"30049011"}}"#
                    )))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(prod_resp.status(), StatusCode::CREATED);
        let prod_bytes = prod_resp.into_body().collect().await.unwrap().to_bytes();
        let prod: serde_json::Value = serde_json::from_slice(&prod_bytes).unwrap();
        let prod_id = prod["data"]["id"].as_i64().unwrap();
        assert_eq!(prod["data"]["name"], "Triphala Churna");

        // Update product
        let upd_resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("PUT")
                    .uri(format!("/api/v1/products/{prod_id}"))
                    .header("content-type", "application/json")
                    .body(Body::from(r#"{"name":"Triphala Churna Classic"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(upd_resp.status(), StatusCode::OK);
        let upd_bytes = upd_resp.into_body().collect().await.unwrap().to_bytes();
        let upd: serde_json::Value = serde_json::from_slice(&upd_bytes).unwrap();
        assert_eq!(upd["data"]["name"], "Triphala Churna Classic");

        // Update category
        let category_update = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("PUT")
                    .uri(format!("/api/v1/categories/{cat_id}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        r#"{"name":"Churna Updated","english_meaning":"Herbal powder"}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(category_update.status(), StatusCode::OK);

        // Create and update a variant
        let variant_resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri(format!("/api/v1/products/{prod_id}/variants"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        r#"{"pack_size_value":"100","pack_size_type":"g"}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(variant_resp.status(), StatusCode::CREATED);
        let variant_bytes = variant_resp.into_body().collect().await.unwrap().to_bytes();
        let variant: serde_json::Value = serde_json::from_slice(&variant_bytes).unwrap();
        let variant_id = variant["data"]["id"].as_i64().unwrap();

        let variant_update = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("PUT")
                    .uri(format!("/api/v1/products/variants/{variant_id}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        r#"{"pack_size_value":"200","pack_size_type":"g"}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(variant_update.status(), StatusCode::OK);

        // Create and update a batch
        let batch_resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri(format!("/api/v1/variants/{variant_id}/batches"))
                    .header("content-type", "application/json")
                    .body(Body::from(r#"{"batch_no":"B-001","mrp":125.0,"mfg_date":"2026-01-01","exp_date":"2027-01-31"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(batch_resp.status(), StatusCode::CREATED);
        let batch_bytes = batch_resp.into_body().collect().await.unwrap().to_bytes();
        let batch: serde_json::Value = serde_json::from_slice(&batch_bytes).unwrap();
        let batch_id = batch["data"]["id"].as_i64().unwrap();

        let batch_update = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("PUT")
                    .uri(format!("/api/v1/products/batches/{batch_id}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        r#"{"batch_no":"B-002","mrp":130.0,"units_sold":4}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(batch_update.status(), StatusCode::OK);

        // Product list must expose nested variants and batches for the browser UI.
        let list_resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/products")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(list_resp.status(), StatusCode::OK);
        let list_bytes = list_resp.into_body().collect().await.unwrap().to_bytes();
        let list: serde_json::Value = serde_json::from_slice(&list_bytes).unwrap();
        let listed = list["data"]
            .as_array()
            .unwrap()
            .iter()
            .find(|item| item["id"].as_i64() == Some(prod_id))
            .unwrap();
        assert_eq!(listed["category_name"], "Churna Updated");
        assert_eq!(listed["variants"][0]["pack_size_value"], "200");
        assert_eq!(listed["variants"][0]["batches"][0]["batch_no"], "B-002");
        assert_eq!(listed["variants"][0]["batches"][0]["units_sold"], 4);

        // Delete batch, variant, product, then category.
        let delete_batch = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("DELETE")
                    .uri(format!("/api/v1/products/batches/{batch_id}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(delete_batch.status(), StatusCode::OK);

        let delete_variant = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("DELETE")
                    .uri(format!("/api/v1/products/variants/{variant_id}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(delete_variant.status(), StatusCode::OK);

        // Delete product & verify 404
        let del_resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("DELETE")
                    .uri(format!("/api/v1/products/{prod_id}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(del_resp.status(), StatusCode::OK);

        let get_after = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri(format!("/api/v1/products/{prod_id}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(get_after.status(), StatusCode::NOT_FOUND);

        let delete_category = app
            .oneshot(
                Request::builder()
                    .method("DELETE")
                    .uri(format!("/api/v1/categories/{cat_id}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(delete_category.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn api_v1_billing_and_analytics_roundtrip() {
        let app = build_router(test_state());

        // 1. Create contact with opening balance 500
        let c_resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/contacts")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        r#"{"name":"Lotus Pharmacy","opening_balance":500.0}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(c_resp.status(), StatusCode::CREATED);
        let c_json: serde_json::Value =
            serde_json::from_slice(&c_resp.into_body().collect().await.unwrap().to_bytes())
                .unwrap();
        let customer_id = c_json["data"]["id"].as_i64().unwrap();

        // 2. Issue invoice for 1000
        let inv_resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/invoices")
                    .header("content-type", "application/json")
                    .body(Body::from(format!(
                        r#"{{"customer_id":{customer_id},"invoice_no":"INV-001","grand_total":1000.0}}"#
                    )))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(inv_resp.status(), StatusCode::CREATED);
        let inv_json: serde_json::Value =
            serde_json::from_slice(&inv_resp.into_body().collect().await.unwrap().to_bytes())
                .unwrap();
        let invoice_id = inv_json["data"]["id"].as_i64().unwrap();

        // 3. Record payment of 600
        let pay_resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/payments")
                    .header("content-type", "application/json")
                    .body(Body::from(format!(
                        r#"{{"customer_id":{customer_id},"invoice_id":{invoice_id},"type":"PAYMENT","amount":600.0}}"#
                    )))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(pay_resp.status(), StatusCode::CREATED);

        // 4. Verify analytics summary: 500 opening + 1000 sales - 600 paid = 900 due
        let kpi_resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/analytics/summary")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(kpi_resp.status(), StatusCode::OK);
        let kpi: serde_json::Value =
            serde_json::from_slice(&kpi_resp.into_body().collect().await.unwrap().to_bytes())
                .unwrap();
        assert_eq!(kpi["data"]["total_contacts"], 1);
        assert_eq!(kpi["data"]["total_invoices"], 1);
        assert_eq!(kpi["data"]["total_payments"], 1);
        assert_eq!(kpi["data"]["gross_sales"], 1000.0);
        assert_eq!(kpi["data"]["total_collected"], 600.0);
        assert_eq!(kpi["data"]["total_outstanding_due"], 900.0);

        // 5. Ledger customer projection uses canonical account-status terms.
        let ledger_resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/billing/ledger/customers")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(ledger_resp.status(), StatusCode::OK);
        let ledger: serde_json::Value =
            serde_json::from_slice(&ledger_resp.into_body().collect().await.unwrap().to_bytes())
                .unwrap();
        let ledger_customer = ledger["data"]
            .as_array()
            .and_then(|rows| rows.iter().find(|row| row["id"].as_i64() == Some(customer_id)))
            .expect("ledger customer must be returned");
        assert_eq!(ledger_customer["balance_due"], 900.0);
        assert_eq!(ledger_customer["current_status"], "OUTSTANDING");

        let credit_resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/invoices/creditnotes")
                    .header("content-type", "application/json")
                    .body(Body::from(format!(
                        r#"{{"customer_id":{customer_id},"invoice_id":{invoice_id},"amount":1000.0,"credit_amount":1000.0}}"#
                    )))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(credit_resp.status(), StatusCode::CREATED);
        let credit_json: serde_json::Value =
            serde_json::from_slice(&credit_resp.into_body().collect().await.unwrap().to_bytes())
                .unwrap();
        let credit_id = credit_json["data"]["id"].as_i64().unwrap();

        let ledger_credit_resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/billing/ledger/customers")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let ledger_after_credit: serde_json::Value =
            serde_json::from_slice(&ledger_credit_resp.into_body().collect().await.unwrap().to_bytes())
                .unwrap();
        let ledger_after_credit = ledger_after_credit["data"]
            .as_array()
            .and_then(|rows| rows.iter().find(|row| row["id"].as_i64() == Some(customer_id)))
            .expect("ledger customer must exist after credit note");
        assert_eq!(ledger_after_credit["balance_due"], -100.0);
        assert_eq!(ledger_after_credit["current_status"], "CREDIT_BALANCE");

        let delete_credit_resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("DELETE")
                    .uri(format!("/api/v1/payments/{credit_id}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(delete_credit_resp.status(), StatusCode::OK);

        // 6. Ledger PDF export must be a real Rust endpoint, not a retired Node route.
        let ledger_pdf = app
            .oneshot(
                Request::builder()
                    .uri(format!(
                        "/api/v1/billing/ledger/export-pdf?customerId={customer_id}&timeFilter=all"
                    ))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(ledger_pdf.status(), StatusCode::OK);
        assert_eq!(
            ledger_pdf
                .headers()
                .get("content-type")
                .and_then(|value| value.to_str().ok()),
            Some("application/pdf")
        );
    }

    #[tokio::test]
    async fn api_v1_medium_domains_roundtrip() {
        let app = build_router(test_state());

        // Manufacturing raw material
        let rm_resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/manufacturing/raw-materials")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        r#"{"name":"Ashwagandha Root","current_stock":42.5}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(rm_resp.status(), StatusCode::CREATED);

        // Directory staff member
        let st_resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/directory/staff")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        r#"{"emp_code":"EMP-001","full_name":"Dr. Mohanta"}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(st_resp.status(), StatusCode::CREATED);

        // Business setting accepted
        let ok_set = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("PUT")
                    .uri("/api/v1/settings")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        r#"{"setting_key":"company_currency","setting_value":"INR"}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(ok_set.status(), StatusCode::OK);

        // Shell/dock key explicitly rejected
        let bad_set = app
            .oneshot(
                Request::builder()
                    .method("PUT")
                    .uri("/api/v1/settings")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        r#"{"setting_key":"dock_auto_hide","setting_value":"true"}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(bad_set.status(), StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn api_v1_auth_and_subresources_end_to_end() {
        let (events_tx, _) = broadcast::channel(16);
        let db = Database::open("file::memory:").expect("in-memory sqlite db");
        let app = build_router(AppState {
            config: Arc::new(AppConfig {
                host: "127.0.0.1".to_string(),
                port: 0,
                env_name: "test".to_string(),
                turso_database_url: "file::memory:".to_string(),
                turso_auth_token: None,
                jwt_secret: Some("e2e-jwt-secret".to_string()),
                nexus_auth_hub_url: "https://auth.faizal.uk/api/auth".to_string(),
                nexus_internal_key: None,
                nexus_app_id: "app_erp_crm_core".to_string(),
                turso_local_replica_path: None,
                turso_sync_interval_secs: 10,
                cors_origins: vec![
                    "https://mac.faizal.uk".to_string(),
                    "https://uca.faizal.uk".to_string(),
                ],
                auth_rpm: 20,
                webhook_rpm: 60,
            }),
            db,
            events_tx,
        });

        // Register user
        let reg = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/auth/register")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        r#"{"username":"owner","password":"StrongPassword123","role":"owner"}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(reg.status(), StatusCode::CREATED);

        // Login -> get Bearer JWT
        let login = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/auth/login")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        r#"{"username":"owner","password":"StrongPassword123"}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(login.status(), StatusCode::OK);
        let login_json: serde_json::Value =
            serde_json::from_slice(&login.into_body().collect().await.unwrap().to_bytes()).unwrap();
        let token = login_json["data"]["access_token"]
            .as_str()
            .unwrap()
            .to_string();
        let auth_val = format!("Bearer {token}");

        // /auth/me with token
        let me = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/auth/me")
                    .header("authorization", &auth_val)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(me.status(), StatusCode::OK);

        // Create contact -> order -> estimate -> BMR -> license -> deadline
        let c_resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/contacts")
                    .header("content-type", "application/json")
                    .header("authorization", &auth_val)
                    .body(Body::from(r#"{"name":"Kalinga Meds"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        let c_json: serde_json::Value =
            serde_json::from_slice(&c_resp.into_body().collect().await.unwrap().to_bytes())
                .unwrap();
        let cid = c_json["data"]["id"].as_i64().unwrap();

        let ord = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/orders")
                    .header("content-type", "application/json")
                    .header("authorization", &auth_val)
                    .body(Body::from(format!(
                        r#"{{"customer_id":{cid},"order_number":"ORD-100","order_notes":"Test order note","total_amount":2500.0}}"#
                    )))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(ord.status(), StatusCode::CREATED);
        let ord_json: serde_json::Value =
            serde_json::from_slice(&ord.into_body().collect().await.unwrap().to_bytes()).unwrap();
        assert_eq!(ord_json["data"]["order_number"], "ORD-100");
        assert_eq!(ord_json["data"]["order_notes"], "Test order note");

        let orders = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("GET")
                    .uri("/api/v1/orders")
                    .header("authorization", &auth_val)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(orders.status(), StatusCode::OK);
        let orders_json: serde_json::Value =
            serde_json::from_slice(&orders.into_body().collect().await.unwrap().to_bytes())
                .unwrap();
        assert_eq!(orders_json["data"][0]["order_number"], "ORD-100");

        let next_order = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("GET")
                    .uri("/api/v1/orders/next-number")
                    .header("authorization", &auth_val)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let next_order_json: serde_json::Value =
            serde_json::from_slice(&next_order.into_body().collect().await.unwrap().to_bytes())
                .unwrap();
        assert_eq!(next_order_json["data"]["order_number"], "ORD-0002");

        let aliased_order = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/orders")
                    .header("content-type", "application/json")
                    .header("authorization", &auth_val)
                    .body(Body::from(format!(
                        r#"{{"customer_id":{cid},"order_no":"ORD-101","notes":"Legacy alias"}}"#
                    )))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(aliased_order.status(), StatusCode::CREATED);

        let est = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/estimates")
                    .header("content-type", "application/json")
                    .header("authorization", &auth_val)
                    .body(Body::from(format!(
                        r#"{{"customer_id":{cid},"estimate_no":"EST-100","grand_total":2500.0}}"#
                    )))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(est.status(), StatusCode::CREATED);

        let bmr = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/manufacturing/bmr")
                    .header("content-type", "application/json")
                    .header("authorization", &auth_val)
                    .body(Body::from(
                        r#"{"batch_no":"BMR-01","product_name":"Triphala","target_qty":500}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(bmr.status(), StatusCode::CREATED);

        let lic = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/directory/licenses")
                    .header("content-type", "application/json")
                    .header("authorization", &auth_val)
                    .body(Body::from(
                        r#"{"license_name":"AYUSH GMP","license_no":"OD-GMP-001"}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(lic.status(), StatusCode::CREATED);

        let dl = app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/directory/deadlines")
                    .header("content-type", "application/json")
                    .header("authorization", &auth_val)
                    .body(Body::from(
                        r#"{"title":"GST Filing","due_date":"2026-12-31"}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(dl.status(), StatusCode::CREATED);
    }

    #[tokio::test]
    async fn api_v1_advanced_erp_crm_flows() {
        let app = build_router(test_state());

        // 1. GST/multi-discount calculator
        let calc = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/billing/calculate")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        r#"{"items":[{"qty":10,"rate":100,"discount_1_percent":10,"gst_percent":12}]}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(calc.status(), StatusCode::OK);
        let calc_json: serde_json::Value =
            serde_json::from_slice(&calc.into_body().collect().await.unwrap().to_bytes()).unwrap();
        assert_eq!(calc_json["data"]["taxable_amount"], 900.0);
        assert_eq!(calc_json["data"]["total_gst"], 108.0);
        assert_eq!(calc_json["data"]["grand_total"], 1008.0);

        // 2. Contact -> Estimate -> Order -> Invoice atomic conversion chain
        let c = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/contacts")
                    .header("content-type", "application/json")
                    .body(Body::from(r#"{"name":"Utkal Distributors"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        let c_json: serde_json::Value =
            serde_json::from_slice(&c.into_body().collect().await.unwrap().to_bytes()).unwrap();
        let cid = c_json["data"]["id"].as_i64().unwrap();

        let est = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/estimates")
                    .header("content-type", "application/json")
                    .body(Body::from(format!(
                        r#"{{"customer_id":{cid},"estimate_no":"E-1","grand_total":1008.0}}"#
                    )))
                    .unwrap(),
            )
            .await
            .unwrap();
        let est_json: serde_json::Value =
            serde_json::from_slice(&est.into_body().collect().await.unwrap().to_bytes()).unwrap();
        let eid = est_json["data"]["id"].as_i64().unwrap();

        let ord = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri(format!("/api/v1/estimates/{eid}/convert-to-order"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(ord.status(), StatusCode::CREATED);
        let ord_json: serde_json::Value =
            serde_json::from_slice(&ord.into_body().collect().await.unwrap().to_bytes()).unwrap();
        let oid = ord_json["data"]["id"].as_i64().unwrap();

        let inv = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri(format!("/api/v1/orders/{oid}/convert-to-invoice"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(inv.status(), StatusCode::CREATED);

        // 3. Aging report reflects converted invoice
        let aging = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/analytics/aging")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(aging.status(), StatusCode::OK);
        let aging_json: serde_json::Value =
            serde_json::from_slice(&aging.into_body().collect().await.unwrap().to_bytes()).unwrap();
        assert_eq!(aging_json["data"]["net_receivable"], 1008.0);

        // 4. Formula + PO + Vault Doc
        let f_resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/manufacturing/formulas")
                    .header("content-type", "application/json")
                    .body(Body::from(r#"{"name":"Triphala Master","batch_size":100}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(f_resp.status(), StatusCode::CREATED);

        let po_resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/manufacturing/purchase-orders")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        r#"{"supplier_name":"Herb Co","po_no":"PO-001","total_amount":5000}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(po_resp.status(), StatusCode::CREATED);

        let doc_resp = app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/directory/documents")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        r#"{"title":"GMP Certificate 2026","category":"Compliance"}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(doc_resp.status(), StatusCode::CREATED);
    }

    #[tokio::test]
    async fn api_v1_parity_flows_roundtrip() {
        let (events_tx, _) = broadcast::channel(16);
        let db = Database::open("file::memory:").expect("in-memory sqlite db");
        let app = build_router(AppState {
            config: Arc::new(AppConfig {
                host: "127.0.0.1".to_string(),
                port: 0,
                env_name: "test".to_string(),
                turso_database_url: "file::memory:".to_string(),
                turso_auth_token: None,
                jwt_secret: Some("parity-jwt-secret".to_string()),
                nexus_auth_hub_url: "https://auth.faizal.uk/api/auth".to_string(),
                nexus_internal_key: None,
                nexus_app_id: "app_erp_crm_core".to_string(),
                turso_local_replica_path: None,
                turso_sync_interval_secs: 10,
                cors_origins: vec![
                    "https://mac.faizal.uk".to_string(),
                    "https://uca.faizal.uk".to_string(),
                ],
                auth_rpm: 20,
                webhook_rpm: 60,
            }),
            db,
            events_tx,
        });

        // Register + login -> get access & refresh tokens
        let _ = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/auth/register")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        r#"{"username":"admin","password":"Password123","role":"owner"}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        let login = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/auth/login")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        r#"{"username":"admin","password":"Password123"}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        let lj: serde_json::Value =
            serde_json::from_slice(&login.into_body().collect().await.unwrap().to_bytes()).unwrap();
        let refresh = lj["data"]["refresh_token"].as_str().unwrap().to_string();

        // Rotate refresh token
        let rot = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/auth/refresh")
                    .header("content-type", "application/json")
                    .body(Body::from(format!(r#"{{"refresh_token":"{refresh}"}}"#)))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(rot.status(), StatusCode::OK);
        let rj: serde_json::Value =
            serde_json::from_slice(&rot.into_body().collect().await.unwrap().to_bytes()).unwrap();
        let auth_val = format!("Bearer {}", rj["data"]["access_token"].as_str().unwrap());

        // Old refresh token is now revoked -> 401
        let reused = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/auth/refresh")
                    .header("content-type", "application/json")
                    .body(Body::from(format!(r#"{{"refresh_token":"{refresh}"}}"#)))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(reused.status(), StatusCode::UNAUTHORIZED);

        // Supplier payment + customer health
        let sp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/manufacturing/supplier-payments")
                    .header("content-type", "application/json")
                    .header("authorization", &auth_val)
                    .body(Body::from(r#"{"supplier_name":"Herb Co","amount":1200}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(sp.status(), StatusCode::CREATED);

        let health = app
            .oneshot(
                Request::builder()
                    .uri("/api/v1/analytics/customer-health")
                    .header("authorization", &auth_val)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(health.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn api_v1_nexus_status_reports_central_auth_without_leaking_key() {
        let app = build_router(test_state());
        let resp = app
            .oneshot(
                Request::builder()
                    .uri("/api/v1/auth/nexus/status")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        let json: serde_json::Value =
            serde_json::from_slice(&resp.into_body().collect().await.unwrap().to_bytes()).unwrap();
        assert_eq!(json["data"]["auth_provider"], "nexus-central-auth");
        assert_eq!(json["data"]["internal_key_configured"], false);
    }

    #[tokio::test]
    async fn api_v1_seed_is_idempotent_and_date_range_works() {
        let app = build_router(test_state());

        // First seed inserts all setup defaults
        let s1 = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/system/seed")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(s1.status(), StatusCode::OK);
        let j1: serde_json::Value =
            serde_json::from_slice(&s1.into_body().collect().await.unwrap().to_bytes()).unwrap();
        assert_eq!(j1["data"]["categories_seeded"], 7);
        assert_eq!(j1["data"]["settings_seeded"], 9);
        assert_eq!(j1["data"]["raw_materials_seeded"], 6);
        assert_eq!(j1["data"]["deadlines_seeded"], 4);
        assert_eq!(j1["data"]["formulas_seeded"], 2);

        // Second seed is a safe no-op (0 duplicates)
        let s2 = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/system/seed")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let j2: serde_json::Value =
            serde_json::from_slice(&s2.into_body().collect().await.unwrap().to_bytes()).unwrap();
        assert_eq!(j2["data"]["categories_seeded"], 0);
        assert_eq!(j2["data"]["settings_seeded"], 0);
        assert_eq!(j2["data"]["raw_materials_seeded"], 0);
        assert_eq!(j2["data"]["deadlines_seeded"], 0);
        assert_eq!(j2["data"]["formulas_seeded"], 0);

        // Date-range analytics endpoint
        let range = app
            .oneshot(
                Request::builder()
                    .uri("/api/v1/analytics/range?from=2026-01-01&to=2026-12-31")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(range.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn strict_cors_allows_configured_origin_and_blocks_unknown() {
        let app = build_router(test_state());

        let allowed = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/health")
                    .header("origin", "https://mac.faizal.uk")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(
            allowed
                .headers()
                .get("access-control-allow-origin")
                .and_then(|v| v.to_str().ok()),
            Some("https://mac.faizal.uk")
        );

        let blocked = app
            .oneshot(
                Request::builder()
                    .uri("/api/v1/health")
                    .header("origin", "https://evil.example.com")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert!(blocked
            .headers()
            .get("access-control-allow-origin")
            .is_none());
    }

    #[tokio::test]
    async fn auth_rate_limiter_returns_429_when_exceeded() {
        let mut state = test_state();
        let mut cfg = (*state.config).clone();
        cfg.auth_rpm = 2;
        state.config = Arc::new(cfg);
        let app = build_router(state);

        for expected in [
            StatusCode::OK,
            StatusCode::OK,
            StatusCode::TOO_MANY_REQUESTS,
        ] {
            let resp = app
                .clone()
                .oneshot(
                    Request::builder()
                        .uri("/api/v1/auth/nexus/status")
                        .header("x-real-ip", "203.0.113.10")
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(resp.status(), expected);
        }
    }
}
