//! Lightweight zero-bloat HMAC-SHA256 bearer token auth (no hard-coded secret fallbacks).

use axum::extract::State;
use axum::http::{header, Request, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::{Deserialize, Serialize};
use serde_json::json;
use sha2::{Digest, Sha256};

use crate::AppState;

/// Authenticated principal extracted from a valid Bearer token.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuthClaims {
    pub sub: String,
    pub role: String,
    pub exp: u64,
}

/// Computes HMAC-SHA256 (RFC 2104) using `sha2` already present in the workspace lockfile.
fn hmac_sha256(key: &[u8], data: &[u8]) -> [u8; 32] {
    const BLOCK_SIZE: usize = 64;
    let mut k_pad = [0u8; BLOCK_SIZE];
    if key.len() > BLOCK_SIZE {
        let hashed = Sha256::digest(key);
        k_pad[..32].copy_from_slice(&hashed);
    } else {
        k_pad[..key.len()].copy_from_slice(key);
    }

    let mut ipad = [0x36u8; BLOCK_SIZE];
    let mut opad = [0x5cu8; BLOCK_SIZE];
    for i in 0..BLOCK_SIZE {
        ipad[i] ^= k_pad[i];
        opad[i] ^= k_pad[i];
    }

    let mut inner = Sha256::new();
    inner.update(ipad);
    inner.update(data);
    let inner_hash = inner.finalize();

    let mut outer = Sha256::new();
    outer.update(opad);
    outer.update(inner_hash);
    outer.finalize().into()
}

fn b64url_encode(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::with_capacity((input.len() + 2) / 3 * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0];
        let b1 = if chunk.len() > 1 { chunk[1] } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] } else { 0 };
        out.push(TABLE[(b0 >> 2) as usize] as char);
        out.push(TABLE[(((b0 & 0x03) << 4) | (b1 >> 4)) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[(((b1 & 0x0f) << 2) | (b2 >> 6)) as usize] as char);
        }
        if chunk.len() > 2 {
            out.push(TABLE[(b2 & 0x3f) as usize] as char);
        }
    }
    out
}

fn b64url_decode(input: &str) -> Option<Vec<u8>> {
    fn val(b: u8) -> Option<u8> {
        match b {
            b'A'..=b'Z' => Some(b - b'A'),
            b'a'..=b'z' => Some(b - b'a' + 26),
            b'0'..=b'9' => Some(b - b'0' + 52),
            b'-' => Some(62),
            b'_' => Some(63),
            _ => None,
        }
    }
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len() * 3 / 4);
    let mut i = 0;
    while i < bytes.len() {
        let v0 = val(bytes[i])?;
        let v1 = val(*bytes.get(i + 1)?)?;
        out.push((v0 << 2) | (v1 >> 4));
        if let Some(&b2) = bytes.get(i + 2) {
            let v2 = val(b2)?;
            out.push(((v1 & 0x0f) << 4) | (v2 >> 2));
            if let Some(&b3) = bytes.get(i + 3) {
                let v3 = val(b3)?;
                out.push(((v2 & 0x03) << 6) | v3);
            }
        }
        i += 4;
    }
    Some(out)
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

/// Deterministic salted SHA-256 hex digest for password storage/verification.
pub fn hash_password(password: &str, salt: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(salt.as_bytes());
    hasher.update(b":");
    hasher.update(password.as_bytes());
    let bytes = hasher.finalize();
    let mut hex = String::with_capacity(64);
    for b in bytes {
        hex.push_str(&format!("{b:02x}"));
    }
    hex
}

/// Constant-time HMAC-SHA256 hex signature check (used for Razorpay webhooks).
pub fn verify_hmac_sha256_hex(secret: &str, payload: &[u8], provided_hex: &str) -> bool {
    let mac = hmac_sha256(secret.as_bytes(), payload);
    let mut expected_hex = String::with_capacity(64);
    for b in mac {
        expected_hex.push_str(&format!("{b:02x}"));
    }
    constant_time_eq(
        expected_hex.as_bytes(),
        provided_hex.trim().to_ascii_lowercase().as_bytes(),
    )
}

/// Constant-time password verification against a stored `salt:hash` string.
pub fn verify_password(password: &str, stored: &str) -> bool {
    let Some((salt, expected_hex)) = stored.split_once(':') else {
        return false;
    };
    let actual_hex = hash_password(password, salt);
    constant_time_eq(actual_hex.as_bytes(), expected_hex.as_bytes())
}

    /// Signs an HS256 JWT token using `secret`.
pub fn sign_jwt(claims: &AuthClaims, secret: &str) -> String {
    let header_b64 = b64url_encode(br#"{"alg":"HS256","typ":"JWT"}"#);
    let payload_json = serde_json::to_vec(claims).unwrap_or_default();
    let payload_b64 = b64url_encode(&payload_json);
    let signing_input = format!("{header_b64}.{payload_b64}");
    let sig = hmac_sha256(secret.as_bytes(), signing_input.as_bytes());
    let sig_b64 = b64url_encode(&sig);
    format!("{signing_input}.{sig_b64}")
}

/// Verifies an HS256 JWT signature and expiration timestamp.
pub fn verify_jwt(token: &str, secret: &str, now_unix: u64) -> Result<AuthClaims, &'static str> {
    let mut parts = token.split('.');
    let header_b64 = parts.next().ok_or("malformed token")?;
    let payload_b64 = parts.next().ok_or("malformed token")?;
    let sig_b64 = parts.next().ok_or("malformed token")?;
    if parts.next().is_some() {
        return Err("malformed token");
    }

    let signing_input = format!("{header_b64}.{payload_b64}");
    let expected = hmac_sha256(secret.as_bytes(), signing_input.as_bytes());
    let provided = b64url_decode(sig_b64).ok_or("invalid signature encoding")?;
    if !constant_time_eq(&expected, &provided) {
        return Err("invalid token signature");
    }

    let payload = b64url_decode(payload_b64).ok_or("invalid payload encoding")?;
    let claims: AuthClaims =
        serde_json::from_slice(&payload).map_err(|_| "invalid claims payload")?;
    if claims.exp < now_unix {
        return Err("token expired");
    }
    Ok(claims)
}

/// Axum middleware that enforces Bearer JWT auth when `ERP_JWT_SECRET` is configured.
/// Production startup fails fast if `ERP_JWT_SECRET` is unset, so production is always protected.
pub async fn require_auth_if_configured(
    State(state): State<AppState>,
    mut req: Request<axum::body::Body>,
    next: Next,
) -> Response {
    let Some(secret) = state.config.jwt_secret.as_deref() else {
        return next.run(req).await;
    };

    let auth_header = req
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "));

    let Some(token) = auth_header else {
        return (
            StatusCode::UNAUTHORIZED,
            Json(json!({
                "ok": false,
                "error": { "code": "UNAUTHORIZED", "message": "Missing Bearer token" }
            })),
        )
            .into_response();
    };

    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);

    // 1. Fast local verification for ERP-signed HS256 JWTs.
    if let Ok(claims) = verify_jwt(token, secret, now) {
        req.extensions_mut().insert(claims);
        return next.run(req).await;
    }

    // 2. Direct pure-Rust verification against Nexus Central Auth (`GET {hub}/me`),
    //    which also enforces live `sqld` token_version revocation with zero shared secrets.
    match verify_via_nexus_hub(&state.config.nexus_auth_hub_url, token, now).await {
        Ok(claims) => {
            req.extensions_mut().insert(claims);
            next.run(req).await
        }
        Err(reason) => (
            StatusCode::UNAUTHORIZED,
            Json(json!({
                "ok": false,
                "error": { "code": "UNAUTHORIZED", "message": reason }
            })),
        )
            .into_response(),
    }
}

async fn verify_via_nexus_hub(
    hub_url: &str,
    token: &str,
    now_unix: u64,
) -> Result<AuthClaims, &'static str> {
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(5))
        .build()
        .map_err(|_| "invalid token signature")?;

    let resp = client
        .get(format!("{}/me", hub_url.trim_end_matches('/')))
        .header(header::AUTHORIZATION, format!("Bearer {token}"))
        .send()
        .await
        .map_err(|_| "invalid token signature")?;

    if !resp.status().is_success() {
        return Err("invalid or revoked Nexus session token");
    }

    let body: serde_json::Value = resp
        .json()
        .await
        .map_err(|_| "invalid Nexus auth response")?;
    let user = body.get("user").ok_or("invalid Nexus auth response")?;
    let sub = user
        .get("id")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .ok_or("invalid Nexus auth response")?
        .to_string();
    let role = user
        .get("role")
        .and_then(|v| v.as_str())
        .unwrap_or("worker")
        .to_string();

    Ok(AuthClaims {
        sub,
        role,
        exp: now_unix + 300,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jwt_sign_and_verify_roundtrip() {
        let secret = "super-secret-test-key";
        let claims = AuthClaims {
            sub: "user-1".to_string(),
            role: "owner".to_string(),
            exp: 2_000_000_000,
        };
        let token = sign_jwt(&claims, secret);
        let decoded = verify_jwt(&token, secret, 1_900_000_000).unwrap();
        assert_eq!(decoded, claims);
        assert!(verify_jwt(&token, "wrong-secret", 1_900_000_000).is_err());
        assert!(verify_jwt(&token, secret, 2_100_000_000).is_err());
    }
}
