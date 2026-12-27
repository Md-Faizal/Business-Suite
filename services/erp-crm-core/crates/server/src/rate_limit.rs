//! Lightweight zero-dependency per-IP fixed-window rate limiter for sensitive routes.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use axum::body::Body;
use axum::extract::State;
use axum::http::{Request, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde_json::json;

#[derive(Clone)]
pub struct RateLimiter {
    limit_per_min: u32,
    buckets: Arc<Mutex<HashMap<String, (u64, u32)>>>,
}

impl RateLimiter {
    pub fn new(limit_per_min: u32) -> Self {
        Self {
            limit_per_min: limit_per_min.max(1),
            buckets: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    pub fn allow(&self, client_key: &str, now_secs: u64) -> bool {
        let window = now_secs / 60;
        let Ok(mut map) = self.buckets.lock() else {
            return true;
        };
        let entry = map.entry(client_key.to_string()).or_insert((window, 0));
        if entry.0 != window {
            *entry = (window, 0);
        }
        if entry.1 >= self.limit_per_min {
            return false;
        }
        entry.1 += 1;
        true
    }
}

fn client_ip(req: &Request<Body>) -> String {
    if let Some(ip) = req
        .headers()
        .get("x-real-ip")
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        return ip.to_string();
    }
    if let Some(ip) = req
        .headers()
        .get("x-forwarded-for")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split(',').next())
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        return ip.to_string();
    }
    "unknown".to_string()
}

pub async fn middleware(
    State(limiter): State<RateLimiter>,
    req: Request<Body>,
    next: Next,
) -> Response {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let ip = client_ip(&req);
    if !limiter.allow(&ip, now) {
        return (
            StatusCode::TOO_MANY_REQUESTS,
            Json(json!({
                "ok": false,
                "error": {
                    "code": "RATE_LIMITED",
                    "message": "Too many requests; please retry after a minute"
                }
            })),
        )
            .into_response();
    }
    next.run(req).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enforces_limit_per_minute_and_resets_next_window() {
        let rl = RateLimiter::new(2);
        assert!(rl.allow("1.2.3.4", 120));
        assert!(rl.allow("1.2.3.4", 125));
        assert!(!rl.allow("1.2.3.4", 130));
        // Next minute window resets
        assert!(rl.allow("1.2.3.4", 180));
    }
}
