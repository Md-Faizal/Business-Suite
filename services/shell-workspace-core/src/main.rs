//! Standalone Rust server for MacOS web shell state & non-business workspace apps.
//! Strictly separated from `services/erp-crm-core/`.

use std::net::SocketAddr;
use std::path::Path;
use std::sync::{Arc, Mutex};

use axum::extract::{Path as AxumPath, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, put};
use axum::{Json, Router};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::json;
use tower_http::compression::CompressionLayer;
use tower_http::cors::CorsLayer;
use tower_http::services::{ServeDir, ServeFile};
use tower_http::trace::TraceLayer;

#[derive(Clone)]
struct AppState {
    conn: Arc<Mutex<Connection>>,
}

#[derive(Debug, Serialize, Deserialize)]
struct NoteRecord {
    id: String,
    title: String,
    content: Option<String>,
    updated_at: String,
}

#[derive(Debug, Deserialize)]
struct NoteInput {
    id: Option<String>,
    title: String,
    content: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
struct CalendarEventRecord {
    id: String,
    title: String,
    date: String,
    time: Option<String>,
    description: Option<String>,
    category: Option<String>,
}

#[derive(Debug, Deserialize)]
struct CalendarEventInput {
    id: Option<String>,
    title: String,
    date: String,
    time: Option<String>,
    description: Option<String>,
    category: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ShellPrefInput {
    pub key: String,
    pub value: String,
}

#[derive(Debug, Serialize, Deserialize)]
struct ReminderItemRecord {
    id: String,
    title: String,
    completed: bool,
}

#[derive(Debug, Deserialize)]
struct ReminderItemInput {
    id: String,
    #[serde(alias = "text")]
    title: String,
    #[serde(default)]
    completed: bool,
}

#[derive(Debug, Deserialize)]
struct SyncRemindersInput {
    #[serde(alias = "reminders")]
    items: Vec<ReminderItemInput>,
}

#[derive(Debug, Deserialize)]
struct QuickNoteInput {
    #[serde(default)]
    title: String,
    #[serde(default)]
    content: String,
}

#[derive(Debug, Deserialize)]
struct PreferenceValueInput {
    value: serde_json::Value,
}

fn open_db(url: &str) -> Result<Connection, String> {
    let path_str = url.strip_prefix("file:").unwrap_or(url);
    let conn = if path_str == ":memory:" {
        Connection::open_in_memory().map_err(|e| e.to_string())?
    } else {
        if let Some(parent) = Path::new(path_str).parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
        }
        Connection::open(path_str).map_err(|e| e.to_string())?
    };
    conn.execute_batch(
        "PRAGMA journal_mode = WAL;
         CREATE TABLE IF NOT EXISTS notes (
             id TEXT PRIMARY KEY,
             title TEXT NOT NULL,
             content TEXT,
             created_at DATETIME DEFAULT CURRENT_TIMESTAMP,
             updated_at DATETIME DEFAULT CURRENT_TIMESTAMP
         );
         CREATE TABLE IF NOT EXISTS calendar_events (
             id TEXT PRIMARY KEY,
             title TEXT NOT NULL,
             date TEXT NOT NULL,
             time TEXT,
             description TEXT,
             category TEXT,
             created_at DATETIME DEFAULT CURRENT_TIMESTAMP,
             updated_at DATETIME DEFAULT CURRENT_TIMESTAMP
         );
         CREATE TABLE IF NOT EXISTS reminders (
             id TEXT PRIMARY KEY,
             title TEXT NOT NULL,
             due_date TEXT,
             completed INTEGER DEFAULT 0,
             created_at DATETIME DEFAULT CURRENT_TIMESTAMP
         );
         CREATE TABLE IF NOT EXISTS reminder_items (
             list_id TEXT NOT NULL,
             id TEXT NOT NULL,
             title TEXT NOT NULL,
             completed INTEGER DEFAULT 0,
             sort_order INTEGER DEFAULT 0,
             updated_at DATETIME DEFAULT CURRENT_TIMESTAMP,
             PRIMARY KEY (list_id, id)
         );
         CREATE TABLE IF NOT EXISTS quick_notes (
             id TEXT PRIMARY KEY,
             title TEXT DEFAULT '',
             content TEXT DEFAULT '',
             updated_at DATETIME DEFAULT CURRENT_TIMESTAMP
         );
         CREATE TABLE IF NOT EXISTS shell_preferences (
             pref_key TEXT PRIMARY KEY,
             pref_value TEXT NOT NULL,
             updated_at DATETIME DEFAULT CURRENT_TIMESTAMP
         );",
    )
    .map_err(|e| e.to_string())?;
    Ok(conn)
}

fn make_id(prefix: &str) -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!("{prefix}_{nanos}")
}

fn err_resp(status: StatusCode, msg: impl Into<String>) -> Response {
    (status, Json(json!({ "ok": false, "error": msg.into() }))).into_response()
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
    Json(json!({
        "ok": true,
        "healthy": true,
        "status": "healthy",
        "service": "shell-workspace-core",
        "node": read_node_name(),
        "load_1m": read_load_1m(),
        "ram_used_pct": read_ram_used_pct(),
        "owns": ["notes", "calendar", "reminders", "desktop_state", "wallpapers", "shell_preferences"]
    }))
}

async fn list_notes(State(s): State<AppState>) -> Response {
    let conn = match s.conn.lock() {
        Ok(c) => c,
        Err(_) => return err_resp(StatusCode::INTERNAL_SERVER_ERROR, "DB lock error"),
    };
    let mut stmt = match conn.prepare(
        "SELECT id, title, content, COALESCE(updated_at, '') FROM notes ORDER BY updated_at DESC",
    ) {
        Ok(st) => st,
        Err(e) => return err_resp(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    };
    let rows = stmt
        .query_map([], |r| {
            Ok(NoteRecord {
                id: r.get(0)?,
                title: r.get(1)?,
                content: r.get(2)?,
                updated_at: r.get(3)?,
            })
        })
        .and_then(|iter| iter.collect::<Result<Vec<_>, _>>());
    match rows {
        Ok(data) => (StatusCode::OK, Json(json!({ "ok": true, "data": data }))).into_response(),
        Err(e) => err_resp(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    }
}

async fn create_note(State(s): State<AppState>, Json(input): Json<NoteInput>) -> Response {
    if input.title.trim().is_empty() {
        return err_resp(StatusCode::BAD_REQUEST, "title is required");
    }
    let id = input.id.unwrap_or_else(|| make_id("note"));
    let conn = match s.conn.lock() {
        Ok(c) => c,
        Err(_) => return err_resp(StatusCode::INTERNAL_SERVER_ERROR, "DB lock error"),
    };
    if let Err(e) = conn.execute(
        "INSERT INTO notes (id, title, content) VALUES (?1, ?2, ?3)
         ON CONFLICT(id) DO UPDATE SET title = excluded.title, content = excluded.content, updated_at = CURRENT_TIMESTAMP",
        params![id, input.title.trim(), input.content],
    ) {
        return err_resp(StatusCode::INTERNAL_SERVER_ERROR, e.to_string());
    }
    (
        StatusCode::CREATED,
        Json(json!({ "ok": true, "data": { "id": id, "title": input.title.trim(), "content": input.content } })),
    )
        .into_response()
}

async fn delete_note(State(s): State<AppState>, AxumPath(id): AxumPath<String>) -> Response {
    let conn = match s.conn.lock() {
        Ok(c) => c,
        Err(_) => return err_resp(StatusCode::INTERNAL_SERVER_ERROR, "DB lock error"),
    };
    match conn.execute("DELETE FROM notes WHERE id = ?1", params![id]) {
        Ok(n) if n > 0 => (StatusCode::OK, Json(json!({ "ok": true, "deleted_id": id }))).into_response(),
        Ok(_) => err_resp(StatusCode::NOT_FOUND, "Note not found"),
        Err(e) => err_resp(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    }
}

async fn list_events(State(s): State<AppState>) -> Response {
    let conn = match s.conn.lock() {
        Ok(c) => c,
        Err(_) => return err_resp(StatusCode::INTERNAL_SERVER_ERROR, "DB lock error"),
    };
    let mut stmt = match conn.prepare(
        "SELECT id, title, date, time, description, category FROM calendar_events ORDER BY date ASC",
    ) {
        Ok(st) => st,
        Err(e) => return err_resp(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    };
    let rows = stmt
        .query_map([], |r| {
            Ok(CalendarEventRecord {
                id: r.get(0)?,
                title: r.get(1)?,
                date: r.get(2)?,
                time: r.get(3)?,
                description: r.get(4)?,
                category: r.get(5)?,
            })
        })
        .and_then(|iter| iter.collect::<Result<Vec<_>, _>>());
    match rows {
        Ok(data) => (StatusCode::OK, Json(json!({ "ok": true, "data": data }))).into_response(),
        Err(e) => err_resp(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    }
}

async fn create_event(State(s): State<AppState>, Json(input): Json<CalendarEventInput>) -> Response {
    if input.title.trim().is_empty() || input.date.trim().is_empty() {
        return err_resp(StatusCode::BAD_REQUEST, "title and date are required");
    }
    let id = input.id.unwrap_or_else(|| make_id("evt"));
    let conn = match s.conn.lock() {
        Ok(c) => c,
        Err(_) => return err_resp(StatusCode::INTERNAL_SERVER_ERROR, "DB lock error"),
    };
    if let Err(e) = conn.execute(
        "INSERT INTO calendar_events (id, title, date, time, description, category)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![id, input.title.trim(), input.date.trim(), input.time, input.description, input.category],
    ) {
        return err_resp(StatusCode::INTERNAL_SERVER_ERROR, e.to_string());
    }
    (
        StatusCode::CREATED,
        Json(json!({ "ok": true, "data": { "id": id, "title": input.title.trim(), "date": input.date.trim() } })),
    )
        .into_response()
}

async fn get_shell_pref(State(s): State<AppState>, AxumPath(key): AxumPath<String>) -> Response {
    let conn = match s.conn.lock() {
        Ok(c) => c,
        Err(_) => return err_resp(StatusCode::INTERNAL_SERVER_ERROR, "DB lock error"),
    };
    let val: Result<Option<String>, _> = conn
        .query_row(
            "SELECT pref_value FROM shell_preferences WHERE pref_key = ?1",
            params![key],
            |r| r.get(0),
        )
        .optional();
    match val {
        Ok(Some(v)) => (StatusCode::OK, Json(json!({ "ok": true, "data": { "key": key, "value": v } }))).into_response(),
        Ok(None) => err_resp(StatusCode::NOT_FOUND, "Preference not found"),
        Err(e) => err_resp(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    }
}

async fn upsert_shell_pref(State(s): State<AppState>, Json(input): Json<ShellPrefInput>) -> Response {
    if input.key.trim().is_empty() {
        return err_resp(StatusCode::BAD_REQUEST, "key is required");
    }
    let conn = match s.conn.lock() {
        Ok(c) => c,
        Err(_) => return err_resp(StatusCode::INTERNAL_SERVER_ERROR, "DB lock error"),
    };
    if let Err(e) = conn.execute(
        "INSERT INTO shell_preferences (pref_key, pref_value) VALUES (?1, ?2)
         ON CONFLICT(pref_key) DO UPDATE SET pref_value = excluded.pref_value, updated_at = CURRENT_TIMESTAMP",
        params![input.key.trim(), input.value],
    ) {
        return err_resp(StatusCode::INTERNAL_SERVER_ERROR, e.to_string());
    }
    (StatusCode::OK, Json(json!({ "ok": true, "data": { "key": input.key.trim(), "value": input.value } }))).into_response()
}

async fn list_reminders(State(s): State<AppState>, AxumPath(list_id): AxumPath<String>) -> Response {
    let conn = match s.conn.lock() {
        Ok(c) => c,
        Err(_) => return err_resp(StatusCode::INTERNAL_SERVER_ERROR, "DB lock error"),
    };
    let mut stmt = match conn.prepare(
        "SELECT id, title, completed FROM reminder_items WHERE list_id = ?1 ORDER BY sort_order ASC, updated_at ASC",
    ) {
        Ok(st) => st,
        Err(e) => return err_resp(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    };
    let rows = stmt
        .query_map(params![list_id], |r| {
            let completed_int: i64 = r.get(2)?;
            Ok(ReminderItemRecord {
                id: r.get(0)?,
                title: r.get(1)?,
                completed: completed_int != 0,
            })
        })
        .and_then(|iter| iter.collect::<Result<Vec<_>, _>>());
    match rows {
        Ok(items) => (
            StatusCode::OK,
            Json(json!({ "ok": true, "data": { "list_id": list_id, "items": items } })),
        )
            .into_response(),
        Err(e) => err_resp(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    }
}

async fn sync_reminders(
    State(s): State<AppState>,
    AxumPath(list_id): AxumPath<String>,
    Json(input): Json<SyncRemindersInput>,
) -> Response {
    let mut conn = match s.conn.lock() {
        Ok(c) => c,
        Err(_) => return err_resp(StatusCode::INTERNAL_SERVER_ERROR, "DB lock error"),
    };
    let tx = match conn.transaction() {
        Ok(t) => t,
        Err(e) => return err_resp(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    };
    if let Err(e) = tx.execute("DELETE FROM reminder_items WHERE list_id = ?1", params![list_id]) {
        return err_resp(StatusCode::INTERNAL_SERVER_ERROR, e.to_string());
    }
    for (idx, item) in input.items.iter().enumerate() {
        if let Err(e) = tx.execute(
            "INSERT INTO reminder_items (list_id, id, title, completed, sort_order, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, CURRENT_TIMESTAMP)",
            params![list_id, item.id.trim(), item.title.trim(), if item.completed { 1 } else { 0 }, idx as i64],
        ) {
            return err_resp(StatusCode::INTERNAL_SERVER_ERROR, e.to_string());
        }
    }
    if let Err(e) = tx.commit() {
        return err_resp(StatusCode::INTERNAL_SERVER_ERROR, e.to_string());
    }
    (
        StatusCode::OK,
        Json(json!({ "ok": true, "data": { "list_id": list_id, "count": input.items.len() } })),
    )
        .into_response()
}

async fn delete_reminders(State(s): State<AppState>, AxumPath(list_id): AxumPath<String>) -> Response {
    let conn = match s.conn.lock() {
        Ok(c) => c,
        Err(_) => return err_resp(StatusCode::INTERNAL_SERVER_ERROR, "DB lock error"),
    };
    match conn.execute("DELETE FROM reminder_items WHERE list_id = ?1", params![list_id]) {
        Ok(deleted) => (
            StatusCode::OK,
            Json(json!({ "ok": true, "data": { "list_id": list_id, "deleted": deleted } })),
        )
            .into_response(),
        Err(e) => err_resp(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    }
}

async fn get_quick_note(State(s): State<AppState>, AxumPath(id): AxumPath<String>) -> Response {
    let conn = match s.conn.lock() {
        Ok(c) => c,
        Err(_) => return err_resp(StatusCode::INTERNAL_SERVER_ERROR, "DB lock error"),
    };
    let row: Result<Option<(String, String, String)>, _> = conn
        .query_row(
            "SELECT COALESCE(title, ''), COALESCE(content, ''), COALESCE(updated_at, '') FROM quick_notes WHERE id = ?1",
            params![id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional();
    match row {
        Ok(Some((title, content, updated_at))) => (
            StatusCode::OK,
            Json(json!({ "ok": true, "data": { "id": id, "title": title, "content": content, "updated_at": updated_at } })),
        )
            .into_response(),
        Ok(None) => (
            StatusCode::OK,
            Json(json!({ "ok": true, "data": { "id": id, "title": "", "content": "", "updated_at": "" } })),
        )
            .into_response(),
        Err(e) => err_resp(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    }
}

async fn upsert_quick_note(
    State(s): State<AppState>,
    AxumPath(id): AxumPath<String>,
    Json(input): Json<QuickNoteInput>,
) -> Response {
    let conn = match s.conn.lock() {
        Ok(c) => c,
        Err(_) => return err_resp(StatusCode::INTERNAL_SERVER_ERROR, "DB lock error"),
    };
    if let Err(e) = conn.execute(
        "INSERT INTO quick_notes (id, title, content, updated_at) VALUES (?1, ?2, ?3, CURRENT_TIMESTAMP)
         ON CONFLICT(id) DO UPDATE SET title = excluded.title, content = excluded.content, updated_at = CURRENT_TIMESTAMP",
        params![id, input.title, input.content],
    ) {
        return err_resp(StatusCode::INTERNAL_SERVER_ERROR, e.to_string());
    }
    (
        StatusCode::OK,
        Json(json!({ "ok": true, "data": { "id": id, "title": input.title, "content": input.content } })),
    )
        .into_response()
}

async fn delete_quick_note(State(s): State<AppState>, AxumPath(id): AxumPath<String>) -> Response {
    let conn = match s.conn.lock() {
        Ok(c) => c,
        Err(_) => return err_resp(StatusCode::INTERNAL_SERVER_ERROR, "DB lock error"),
    };
    match conn.execute("DELETE FROM quick_notes WHERE id = ?1", params![id]) {
        Ok(n) if n > 0 => (StatusCode::OK, Json(json!({ "ok": true, "data": { "deleted_id": id } }))).into_response(),
        Ok(_) => err_resp(StatusCode::NOT_FOUND, "Quick note not found"),
        Err(e) => err_resp(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    }
}

async fn get_preference(State(s): State<AppState>, AxumPath(key): AxumPath<String>) -> Response {
    let conn = match s.conn.lock() {
        Ok(c) => c,
        Err(_) => return err_resp(StatusCode::INTERNAL_SERVER_ERROR, "DB lock error"),
    };
    let val: Result<Option<String>, _> = conn
        .query_row(
            "SELECT pref_value FROM shell_preferences WHERE pref_key = ?1",
            params![key],
            |r| r.get(0),
        )
        .optional();
    match val {
        Ok(Some(raw)) => {
            let parsed = serde_json::from_str::<serde_json::Value>(&raw)
                .unwrap_or_else(|_| serde_json::Value::String(raw));
            (StatusCode::OK, Json(json!({ "ok": true, "data": { "key": key, "value": parsed, "is_default": false } }))).into_response()
        }
        Ok(None) => (StatusCode::OK, Json(json!({ "ok": true, "data": { "key": key, "value": null, "is_default": true } }))).into_response(),
        Err(e) => err_resp(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    }
}

async fn put_preference(
    State(s): State<AppState>,
    AxumPath(key): AxumPath<String>,
    Json(input): Json<PreferenceValueInput>,
) -> Response {
    let trimmed = key.trim();
    if trimmed.is_empty() {
        return err_resp(StatusCode::BAD_REQUEST, "key is required");
    }
    let serialized = match &input.value {
        serde_json::Value::String(s) => s.clone(),
        other => other.to_string(),
    };
    let conn = match s.conn.lock() {
        Ok(c) => c,
        Err(_) => return err_resp(StatusCode::INTERNAL_SERVER_ERROR, "DB lock error"),
    };
    if let Err(e) = conn.execute(
        "INSERT INTO shell_preferences (pref_key, pref_value, updated_at) VALUES (?1, ?2, CURRENT_TIMESTAMP)
         ON CONFLICT(pref_key) DO UPDATE SET pref_value = excluded.pref_value, updated_at = CURRENT_TIMESTAMP",
        params![trimmed, serialized],
    ) {
        return err_resp(StatusCode::INTERNAL_SERVER_ERROR, e.to_string());
    }
    (StatusCode::OK, Json(json!({ "ok": true, "data": { "key": trimmed, "value": input.value } }))).into_response()
}

fn build_router(state: AppState) -> Router {
    let api = Router::new()
        .route("/health", get(health))
        .route("/notes", get(list_notes).post(create_note))
        .route("/notes/:id", delete(delete_note))
        .route("/quick-notes/:id", get(get_quick_note).put(upsert_quick_note).delete(delete_quick_note))
        .route("/reminders/:list_id", get(list_reminders).put(sync_reminders).delete(delete_reminders))
        .route("/calendar/events", get(list_events).post(create_event))
        .route("/preferences/:key", get(get_preference).put(put_preference))
        .route("/shell/preferences", put(upsert_shell_pref))
        .route("/shell/preferences/:key", get(get_shell_pref));

    let static_dir = std::env::var("SHELL_STATIC_DIR").unwrap_or_else(|_| "/app/public".to_string());
    let index_file = format!("{static_dir}/index.html");
    let pay_file = format!("{static_dir}/payment-gateway.html");
    let plant_file = format!("{static_dir}/order-fulfillment.html");
    let ship_file = format!("{static_dir}/shipment-track.html");
    let static_service = ServeDir::new(&static_dir).not_found_service(ServeFile::new(index_file));

    Router::new()
        .route("/health", get(health))
        .route("/customer-ledger", get(|| async { axum::response::Redirect::permanent("https://uca.faizal.uk/") }))
        .route("/ledger", get(|| async { axum::response::Redirect::permanent("https://uca.faizal.uk/") }))
        .route("/ledger/:token", get(|AxumPath(token): AxumPath<String>| async move {
            axum::response::Redirect::permanent(&format!("https://uca.faizal.uk/l/{token}"))
        }))
        .route("/l", get(|| async { axum::response::Redirect::permanent("https://uca.faizal.uk/") }))
        .route("/l/:token", get(|AxumPath(token): AxumPath<String>| async move {
            axum::response::Redirect::permanent(&format!("https://uca.faizal.uk/l/{token}"))
        }))
        .route("/payment-gateway", axum::routing::get_service(ServeFile::new(pay_file.clone())))
        .route("/pay", axum::routing::get_service(ServeFile::new(pay_file.clone())))
        .route("/pay/:code", axum::routing::get_service(ServeFile::new(pay_file.clone())))
        .route("/p/:code", axum::routing::get_service(ServeFile::new(pay_file)))
        .route("/order-fulfillment", axum::routing::get_service(ServeFile::new(plant_file.clone())))
        .route("/order-fulfillment/:id", axum::routing::get_service(ServeFile::new(plant_file.clone())))
        .route("/plant", axum::routing::get_service(ServeFile::new(plant_file.clone())))
        .route("/plant/:id", axum::routing::get_service(ServeFile::new(plant_file)))
        .route("/track/shipment", axum::routing::get_service(ServeFile::new(ship_file.clone())))
        .route("/shipment", axum::routing::get_service(ServeFile::new(ship_file.clone())))
        .route("/shipment/:id", axum::routing::get_service(ServeFile::new(ship_file.clone())))
        .route("/s/:id", axum::routing::get_service(ServeFile::new(ship_file)))
        .nest("/api/v1", api)
        .fallback_service(static_service)
        .layer(CompressionLayer::new())
        .layer(CorsLayer::permissive())
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "shell_workspace_core=info,tower_http=info".into()),
        )
        .init();

    let host = std::env::var("SHELL_HOST").unwrap_or_else(|_| "0.0.0.0".to_string());
    let port: u16 = std::env::var("SHELL_PORT")
        .unwrap_or_else(|_| "4200".to_string())
        .parse()
        .expect("valid SHELL_PORT");
    let db_url = std::env::var("SHELL_DATABASE_URL")
        .unwrap_or_else(|_| "file:./database/shell_workspace.db".to_string());

    let conn = open_db(&db_url).expect("open shell workspace db");
    let app = build_router(AppState {
        conn: Arc::new(Mutex::new(conn)),
    });

    let addr: SocketAddr = format!("{host}:{port}").parse().expect("valid bind addr");
    tracing::info!(%addr, "Starting standalone shell-workspace-core server");
    let listener = tokio::net::TcpListener::bind(addr).await.expect("bind");
    axum::serve(listener, app)
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await
        .expect("serve");
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::Request;
    use http_body_util::BodyExt;
    use tower::ServiceExt;

    fn test_app() -> Router {
        build_router(AppState {
            conn: Arc::new(Mutex::new(open_db("file::memory:").unwrap())),
        })
    }

    #[tokio::test]
    async fn notes_calendar_and_shell_prefs_roundtrip() {
        let app = test_app();

        let n = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/notes")
                    .header("content-type", "application/json")
                    .body(Body::from(r#"{"title":"Release Notes","content":"All green"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(n.status(), StatusCode::CREATED);
        let nj: serde_json::Value =
            serde_json::from_slice(&n.into_body().collect().await.unwrap().to_bytes()).unwrap();
        let nid = nj["data"]["id"].as_str().unwrap().to_string();

        let e = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/calendar/events")
                    .header("content-type", "application/json")
                    .body(Body::from(r#"{"title":"Maintenance Window","date":"2026-12-27"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(e.status(), StatusCode::CREATED);

        let p = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("PUT")
                    .uri("/api/v1/shell/preferences")
                    .header("content-type", "application/json")
                    .body(Body::from(r#"{"key":"dock_auto_hide","value":"true"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(p.status(), StatusCode::OK);

        let gp = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/shell/preferences/dock_auto_hide")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(gp.status(), StatusCode::OK);

        let dn = app
            .oneshot(
                Request::builder()
                    .method("DELETE")
                    .uri(format!("/api/v1/notes/{nid}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(dn.status(), StatusCode::OK);
    }
}
