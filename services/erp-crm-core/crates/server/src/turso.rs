//! Self-hosted Turso (`libsql`) connection factory supporting all 3 modes with ONE driver:
//! - Local SQLite file (`file:./database/erp_core.db` or `:memory:`)
//! - Remote `sqld` (`http://...` or `libsql://...`)
//! - Embedded local replica syncing continuously with `my-mac` primary `sqld`

#[cfg(feature = "db-libsql")]
use std::time::Duration;

#[cfg(feature = "db-libsql")]
use crate::config::AppConfig;

#[cfg(feature = "db-libsql")]
pub async fn open_libsql_database(config: &AppConfig) -> Result<libsql::Database, String> {
    let url = config.turso_database_url.trim();
    let is_remote = url.starts_with("libsql://")
        || url.starts_with("http://")
        || url.starts_with("https://");

    if is_remote {
        let token = config.turso_auth_token.clone().unwrap_or_default();
        if let Some(replica_path) = config.turso_local_replica_path.as_deref() {
            libsql::Builder::new_remote_replica(replica_path, url.to_string(), token)
                .sync_interval(Duration::from_secs(config.turso_sync_interval_secs))
                .build()
                .await
                .map_err(|e| format!("open libsql remote replica ({replica_path} -> {url}): {e}"))
        } else {
            libsql::Builder::new_remote(url.to_string(), token)
                .build()
                .await
                .map_err(|e| format!("open libsql remote ({url}): {e}"))
        }
    } else {
        let path = url.strip_prefix("file:").unwrap_or(url);
        if path == ":memory:" {
            libsql::Builder::new_local(":memory:")
                .build()
                .await
                .map_err(|e| format!("open libsql in-memory db: {e}"))
        } else {
            libsql::Builder::new_local(path)
                .build()
                .await
                .map_err(|e| format!("open libsql local db ({path}): {e}"))
        }
    }
}

#[cfg(all(test, feature = "db-libsql"))]
mod tests {
    use super::*;

    #[tokio::test]
    async fn libsql_local_in_memory_roundtrip() {
        let cfg = AppConfig {
            host: "127.0.0.1".to_string(),
            port: 0,
            env_name: "test".to_string(),
            turso_database_url: "file::memory:".to_string(),
            turso_auth_token: None,
            jwt_secret: None,
            nexus_auth_hub_url: "https://faizal.uk/api/auth".to_string(),
            nexus_internal_key: None,
            nexus_app_id: "app_erp_crm_core".to_string(),
            turso_local_replica_path: None,
            turso_sync_interval_secs: 10,
            cors_origins: vec![],
            auth_rpm: 20,
            webhook_rpm: 60,
        };
        let db = open_libsql_database(&cfg).await.expect("open libsql");
        let conn = db.connect().expect("connect");
        conn.execute("CREATE TABLE t (id INTEGER PRIMARY KEY, name TEXT)", ())
            .await
            .unwrap();
        conn.execute("INSERT INTO t (name) VALUES (?1)", ["turso-ok"])
            .await
            .unwrap();
        let mut rows = conn.query("SELECT name FROM t WHERE id = 1", ()).await.unwrap();
        let row = rows.next().await.unwrap().unwrap();
        let name: String = row.get(0).unwrap();
        assert_eq!(name, "turso-ok");
    }
}
