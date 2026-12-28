//! Fail-fast server configuration with zero hard-coded secret fallbacks.

use std::env;

#[derive(Debug, Clone)]
pub struct AppConfig {
    pub host: String,
    pub port: u16,
    pub env_name: String,
    /// Turso/libSQL connection URL (e.g., `file:./database/erp.db` or `libsql://...`).
    pub turso_database_url: String,
    pub turso_auth_token: Option<String>,
    /// Required in production; never populated from hard-coded defaults.
    pub jwt_secret: Option<String>,
    /// Nexus Central Auth Hub base URL (e.g., `https://auth.faizal.uk/api/auth`).
    pub nexus_auth_hub_url: String,
    /// Optional internal service key (`NEXUS_INTERNAL_KEY`); never defaulted to a hard-coded literal.
    pub nexus_internal_key: Option<String>,
    /// App identifier sent to Nexus Central Auth.
    pub nexus_app_id: String,
    /// Optional local replica path for Turso embedded replica sync (`TURSO_LOCAL_REPLICA_PATH`).
    pub turso_local_replica_path: Option<String>,
    /// Sync interval in seconds for Turso embedded replicas (`TURSO_SYNC_INTERVAL_SECS`).
    pub turso_sync_interval_secs: u64,
    /// Explicit CORS allowed origins (`ERP_CORS_ORIGINS`, comma-separated).
    pub cors_origins: Vec<String>,
    /// Per-IP requests per minute allowed on `/api/v1/auth/*` (`ERP_AUTH_RPM`).
    pub auth_rpm: u32,
    /// Per-IP requests per minute allowed on `/api/v1/billing/webhooks/*` (`ERP_WEBHOOK_RPM`).
    pub webhook_rpm: u32,
}

impl AppConfig {
    pub fn from_env() -> Result<Self, String> {
        let env_name = env::var("NODE_ENV")
            .or_else(|_| env::var("APP_ENV"))
            .unwrap_or_else(|_| "development".to_string());
        let is_prod = env_name.eq_ignore_ascii_case("production");

        let host = env::var("ERP_HOST").unwrap_or_else(|_| "0.0.0.0".to_string());
        let port = env::var("ERP_PORT")
            .unwrap_or_else(|_| "4100".to_string())
            .parse::<u16>()
            .map_err(|e| format!("Invalid ERP_PORT: {e}"))?;

        let turso_database_url = env::var("TURSO_DATABASE_URL")
            .unwrap_or_else(|_| "file:./database/erp_core.db".to_string());
        let turso_auth_token = env::var("TURSO_AUTH_TOKEN").ok().filter(|s| !s.is_empty());

        let jwt_secret = env::var("ERP_JWT_SECRET")
            .ok()
            .filter(|s| !s.trim().is_empty());

        if is_prod && jwt_secret.is_none() {
            return Err("ERP_JWT_SECRET is required when running in production".to_string());
        }

        let nexus_auth_hub_url = env::var("NEXUS_AUTH_HUB_URL")
            .unwrap_or_else(|_| "https://auth.faizal.uk/api/auth".to_string())
            .trim_end_matches('/')
            .to_string();
        let nexus_internal_key = env::var("NEXUS_INTERNAL_KEY")
            .ok()
            .filter(|s| !s.trim().is_empty());
        let nexus_app_id = env::var("NEXUS_APP_ID")
            .unwrap_or_else(|_| "app_erp_crm_core".to_string());

        let turso_local_replica_path = env::var("TURSO_LOCAL_REPLICA_PATH")
            .ok()
            .filter(|s| !s.trim().is_empty());
        let turso_sync_interval_secs = env::var("TURSO_SYNC_INTERVAL_SECS")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(10);

        let default_origins = "https://mac.faizal.uk,https://uca.faizal.uk,http://localhost:5173,http://127.0.0.1:5173";
        let cors_origins = env::var("ERP_CORS_ORIGINS")
            .unwrap_or_else(|_| default_origins.to_string())
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string)
            .collect();

        let auth_rpm = env::var("ERP_AUTH_RPM")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(20);
        let webhook_rpm = env::var("ERP_WEBHOOK_RPM")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(60);

        Ok(Self {
            host,
            port,
            env_name,
            turso_database_url,
            turso_auth_token,
            jwt_secret,
            nexus_auth_hub_url,
            nexus_internal_key,
            nexus_app_id,
            turso_local_replica_path,
            turso_sync_interval_secs,
            cors_origins,
            auth_rpm,
            webhook_rpm,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fails_fast_without_secret_in_production() {
        env::set_var("APP_ENV", "production");
        env::remove_var("NODE_ENV");
        env::remove_var("ERP_JWT_SECRET");
        let err = AppConfig::from_env().unwrap_err();
        assert!(err.contains("ERP_JWT_SECRET"));
        env::remove_var("APP_ENV");
    }
}
