use std::str::FromStr;

use axum::http::{header, HeaderMap};
use rand::RngCore;
use serde::Serialize;
use sha2::{Digest, Sha256};
use sqlx::SqlitePool;
use subtle::ConstantTimeEq;
use uuid::Uuid;

use crate::auth::{AuthUser, Role};
use crate::error::ApiError;

/// Cookie name shared by the browser SPA and the native clients.
pub const COOKIE_NAME: &str = "session";

/// 32 random bytes rendered as hex (64 chars). Only ever leaves the server once.
pub fn generate_token() -> String {
    let mut bytes = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut bytes);
    hex::encode(bytes)
}

/// Stored form of a token: SHA-256 hex. The raw token is never persisted.
pub fn hash_token(token: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(token.as_bytes());
    hex::encode(hasher.finalize())
}

/// Length-checked constant-time comparison for token hashes / secrets.
pub fn constant_time_eq(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    a.ct_eq(b).into()
}

/// `session=<token>; HttpOnly; Secure; SameSite=Lax; Path=/; Max-Age=<secs>`
pub fn session_cookie(token: &str, max_age_secs: i64) -> String {
    format!(
        "{}={}; HttpOnly; Secure; SameSite=Lax; Path=/; Max-Age={}",
        COOKIE_NAME,
        token,
        max_age_secs.max(0)
    )
}

/// Cookie sent on logout so browsers drop the session immediately.
pub fn clear_cookie() -> String {
    format!(
        "{}=; HttpOnly; Secure; SameSite=Lax; Path=/; Max-Age=0",
        COOKIE_NAME
    )
}

/// Browser cookie lifetime: trusted devices slide for `trust_device_days`,
/// ordinary sessions expire after `session_ttl_hours`.
pub fn max_age_secs(trusted: bool, session_ttl_hours: i64, trust_device_days: i64) -> i64 {
    if trusted {
        trust_device_days.max(1).saturating_mul(86_400)
    } else {
        session_ttl_hours.max(1).saturating_mul(3_600)
    }
}

/// Reads the raw token from `Authorization: Bearer <t>` or the `session` cookie.
pub fn token_from_headers(headers: &HeaderMap) -> Option<String> {
    if let Some(value) = headers
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
    {
        let trimmed = value.trim();
        // Compare the ASCII scheme on bytes so slicing at 7 is always a char boundary.
        if trimmed.len() > 7 && trimmed.as_bytes()[..7].eq_ignore_ascii_case(b"bearer ") {
            let token = trimmed[7..].trim();
            if !token.is_empty() {
                return Some(token.to_string());
            }
        }
    }

    let cookie = headers.get(header::COOKIE)?.to_str().ok()?;
    for part in cookie.split(';') {
        if let Some(value) = part.trim().strip_prefix("session=") {
            if !value.is_empty() {
                return Some(value.to_string());
            }
        }
    }
    None
}

/// Row returned by the session listing endpoint.
#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct SessionRow {
    pub id: String,
    pub device_name: Option<String>,
    pub user_agent: Option<String>,
    pub is_trusted: bool,
    pub created_at: Option<String>,
    pub last_seen_at: Option<String>,
    pub expires_at: String,
}

/// Row returned by the WebDAV token listing endpoint (never contains the hash).
#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct WebdavTokenRow {
    pub id: String,
    pub name: String,
    pub created_at: Option<String>,
    pub last_used_at: Option<String>,
}

/// Creates a session row and returns `(session_id, raw_token)`.
/// Time math stays in SQLite so `expires_at` and `datetime('now')` always share
/// the same text format and compare lexically.
pub async fn create_session(
    pool: &SqlitePool,
    user_id: &str,
    device_name: Option<&str>,
    user_agent: Option<&str>,
    trusted: bool,
    session_ttl_hours: i64,
    trust_device_days: i64,
) -> Result<(String, String), ApiError> {
    let token = generate_token();
    let token_hash = hash_token(&token);
    let session_id = Uuid::new_v4().to_string();
    let modifier = if trusted {
        format!("+{} days", trust_device_days.max(1))
    } else {
        format!("+{} hours", session_ttl_hours.max(1))
    };

    sqlx::query(
        "INSERT INTO sessions (id, user_id, token_hash, device_name, user_agent, is_trusted, \
         created_at, last_seen_at, expires_at) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, datetime('now'), datetime('now'), datetime('now', ?7))",
    )
    .bind(&session_id)
    .bind(user_id)
    .bind(&token_hash)
    .bind(device_name)
    .bind(user_agent)
    .bind(trusted)
    .bind(&modifier)
    .execute(pool)
    .await?;

    Ok((session_id, token))
}

/// Looks up a live session by raw token. Trusted devices slide forward on every
/// use; ordinary sessions only refresh `last_seen_at`.
pub async fn lookup_session(
    pool: &SqlitePool,
    token: &str,
    trust_device_days: i64,
) -> Result<Option<AuthUser>, ApiError> {
    let candidate = hash_token(token);

    let row: Option<(String, String, i64, String, String, String)> = sqlx::query_as(
        "SELECT s.id, s.token_hash, s.is_trusted, u.id, u.username, u.role \
         FROM sessions s JOIN users u ON u.id = s.user_id \
         WHERE s.token_hash = ?1 AND s.revoked_at IS NULL \
           AND s.expires_at > datetime('now') AND u.is_active = 1",
    )
    .bind(&candidate)
    .fetch_optional(pool)
    .await?;

    let Some((session_id, stored_hash, is_trusted, user_id, username, role)) = row else {
        return Ok(None);
    };

    // vidme-session-ct: the index lookup already matched, but keep the secret
    // comparison constant-time so timing never depends on the stored hash.
    if !constant_time_eq(&stored_hash, &candidate) {
        return Ok(None);
    }

    if is_trusted != 0 {
        let modifier = format!("+{} days", trust_device_days.max(1));
        let _ = sqlx::query(
            "UPDATE sessions SET expires_at = datetime('now', ?1), last_seen_at = datetime('now') \
             WHERE id = ?2",
        )
        .bind(&modifier)
        .bind(&session_id)
        .execute(pool)
        .await;
    } else {
        let _ = sqlx::query("UPDATE sessions SET last_seen_at = datetime('now') WHERE id = ?1")
            .bind(&session_id)
            .execute(pool)
            .await;
    }

    let role = Role::from_str(&role).map_err(|_| ApiError::internal())?;
    Ok(Some(AuthUser {
        id: user_id,
        username,
        role,
    }))
}

/// Revokes the session that owns `token` (used by logout).
pub async fn revoke_session_by_token(pool: &SqlitePool, token: &str) -> Result<bool, ApiError> {
    let hash = hash_token(token);
    let result = sqlx::query(
        "UPDATE sessions SET revoked_at = datetime('now') \
         WHERE token_hash = ?1 AND revoked_at IS NULL",
    )
    .bind(&hash)
    .execute(pool)
    .await?;
    Ok(result.rows_affected() > 0)
}

/// Revokes one of the caller's own sessions.
pub async fn revoke_session(
    pool: &SqlitePool,
    user_id: &str,
    session_id: &str,
) -> Result<bool, ApiError> {
    let result = sqlx::query(
        "UPDATE sessions SET revoked_at = datetime('now') \
         WHERE id = ?1 AND user_id = ?2 AND revoked_at IS NULL",
    )
    .bind(session_id)
    .bind(user_id)
    .execute(pool)
    .await?;
    Ok(result.rows_affected() > 0)
}

/// Lists the caller's live sessions.
pub async fn list_sessions(pool: &SqlitePool, user_id: &str) -> Result<Vec<SessionRow>, ApiError> {
    let rows: Vec<SessionRow> = sqlx::query_as(
        "SELECT id, device_name, user_agent, is_trusted, created_at, last_seen_at, expires_at \
         FROM sessions \
         WHERE user_id = ?1 AND revoked_at IS NULL AND expires_at > datetime('now') \
         ORDER BY created_at DESC",
    )
    .bind(user_id)
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

/// Creates a WebDAV token and returns `(token_id, raw_token)`. The raw token is
/// shown to the client once; only its SHA-256 hash is stored.
pub async fn create_webdav_token(
    pool: &SqlitePool,
    user_id: &str,
    name: &str,
) -> Result<(String, String), ApiError> {
    let id = Uuid::new_v4().to_string();
    let token = generate_token();
    let token_hash = hash_token(&token);

    sqlx::query(
        "INSERT INTO webdav_tokens (id, user_id, name, token_hash, created_at) \
         VALUES (?1, ?2, ?3, ?4, datetime('now'))",
    )
    .bind(&id)
    .bind(user_id)
    .bind(name)
    .bind(&token_hash)
    .execute(pool)
    .await?;

    Ok((id, token))
}

pub async fn list_webdav_tokens(
    pool: &SqlitePool,
    user_id: &str,
) -> Result<Vec<WebdavTokenRow>, ApiError> {
    let rows: Vec<WebdavTokenRow> = sqlx::query_as(
        "SELECT id, name, created_at, last_used_at FROM webdav_tokens \
         WHERE user_id = ?1 AND revoked_at IS NULL ORDER BY created_at DESC",
    )
    .bind(user_id)
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

pub async fn revoke_webdav_token(
    pool: &SqlitePool,
    user_id: &str,
    token_id: &str,
) -> Result<bool, ApiError> {
    let result = sqlx::query(
        "UPDATE webdav_tokens SET revoked_at = datetime('now') \
         WHERE id = ?1 AND user_id = ?2 AND revoked_at IS NULL",
    )
    .bind(token_id)
    .bind(user_id)
    .execute(pool)
    .await?;
    Ok(result.rows_affected() > 0)
}
