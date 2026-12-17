use std::str::FromStr;

use axum::{
    extract::{Path, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    Extension, Json,
};
use serde::Deserialize;
use serde_json::json;
use uuid::Uuid;

use crate::auth::{password, AuthUser, Role};
use crate::error::ApiError;
use crate::state::AppState;

const MIN_PASSWORD_LEN: usize = 8;
const MAX_USERNAME_LEN: usize = 64;

#[derive(Debug, Clone, serde::Serialize, sqlx::FromRow)]
pub struct UserRow {
    pub id: String,
    pub username: String,
    pub role: String,
    pub is_active: bool,
    pub created_at: Option<String>,
}

fn parse_role(raw: Option<&str>) -> Result<Role, ApiError> {
    match raw {
        None => Ok(Role::Uploader),
        Some(value) => Role::from_str(value.trim())
            .map_err(|_| ApiError::bad_request("invalid_role", "Role must be admin or uploader")),
    }
}

fn validate_username(username: &str) -> Result<String, ApiError> {
    let trimmed = username.trim().to_string();
    if trimmed.is_empty() || trimmed.len() > MAX_USERNAME_LEN {
        return Err(ApiError::bad_request(
            "invalid_username",
            "Username must be 1..64 characters",
        ));
    }
    Ok(trimmed)
}

fn validate_password(password: &str) -> Result<(), ApiError> {
    if password.len() < MIN_PASSWORD_LEN {
        return Err(ApiError::bad_request(
            "weak_password",
            format!("Password must be at least {} characters", MIN_PASSWORD_LEN),
        ));
    }
    Ok(())
}

// GET /api/admin/users
pub async fn list_users(State(state): State<AppState>) -> Result<Json<Vec<UserRow>>, ApiError> {
    let rows: Vec<UserRow> = sqlx::query_as(
        "SELECT id, username, role, is_active, created_at FROM users ORDER BY created_at ASC",
    )
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(rows))
}

#[derive(Deserialize)]
pub struct CreateUserPayload {
    pub username: String,
    pub password: String,
    #[serde(default)]
    pub role: Option<String>,
}

// POST /api/admin/users
pub async fn create_user(
    State(state): State<AppState>,
    Json(payload): Json<CreateUserPayload>,
) -> Result<Response, ApiError> {
    let username = validate_username(&payload.username)?;
    validate_password(&payload.password)?;
    let role = parse_role(payload.role.as_deref())?;

    let existing: Option<i64> = sqlx::query_scalar("SELECT 1 FROM users WHERE username = ?1")
        .bind(&username)
        .fetch_optional(&state.pool)
        .await?;
    if existing.is_some() {
        return Err(ApiError::conflict(
            "username_taken",
            "Username already exists",
        ));
    }

    let hash = password::hash_password(&state.argon_semaphore, &payload.password).await?;
    let id = Uuid::new_v4().to_string();

    sqlx::query(
        "INSERT INTO users (id, username, password_hash, role, is_active) \
         VALUES (?1, ?2, ?3, ?4, 1)",
    )
    .bind(&id)
    .bind(&username)
    .bind(&hash)
    .bind(role.as_str())
    .execute(&state.pool)
    .await?;

    tracing::info!("User created: {} ({})", username, role);

    Ok((
        StatusCode::CREATED,
        Json(UserRow {
            id,
            username,
            role: role.as_str().to_string(),
            is_active: true,
            created_at: None,
        }),
    )
        .into_response())
}

#[derive(Deserialize)]
pub struct UpdateUserPayload {
    #[serde(default)]
    pub role: Option<String>,
    #[serde(default)]
    pub is_active: Option<bool>,
    #[serde(default)]
    pub password: Option<String>,
}

// PATCH /api/admin/users/:id
pub async fn update_user(
    State(state): State<AppState>,
    Extension(actor): Extension<AuthUser>,
    Path(id): Path<String>,
    Json(payload): Json<UpdateUserPayload>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let current: Option<(String, i64)> =
        sqlx::query_as("SELECT role, is_active FROM users WHERE id = ?1")
            .bind(&id)
            .fetch_optional(&state.pool)
            .await?;
    let Some((current_role, current_active)) = current else {
        return Err(ApiError::not_found("User not found"));
    };

    let role = match payload.role.as_deref() {
        Some(value) => parse_role(Some(value))?,
        None => Role::from_str(&current_role).map_err(|_| ApiError::internal())?,
    };
    let is_active = payload.is_active.unwrap_or(current_active != 0);

    // Lockout guard: an admin cannot demote or deactivate themselves.
    if actor.id == id && (role != Role::Admin || !is_active) {
        return Err(ApiError::bad_request(
            "self_lockout",
            "You cannot demote or deactivate your own account",
        ));
    }

    let password_hash = match payload.password.as_deref() {
        Some(value) if !value.is_empty() => {
            validate_password(value)?;
            Some(password::hash_password(&state.argon_semaphore, value).await?)
        }
        _ => None,
    };

    sqlx::query(
        "UPDATE users SET role = ?1, is_active = ?2, \
         password_hash = COALESCE(?3, password_hash) WHERE id = ?4",
    )
    .bind(role.as_str())
    .bind(is_active)
    .bind(password_hash)
    .bind(&id)
    .execute(&state.pool)
    .await?;

    if !is_active {
        // Deactivating a user must not leave their sessions alive.
        let _ = sqlx::query(
            "UPDATE sessions SET revoked_at = datetime('now') \
             WHERE user_id = ?1 AND revoked_at IS NULL",
        )
        .bind(&id)
        .execute(&state.pool)
        .await;
    }

    tracing::info!("User updated: {} role={} active={}", id, role, is_active);
    Ok(Json(json!({ "ok": true })))
}

// DELETE /api/admin/users/:id
pub async fn delete_user(
    State(state): State<AppState>,
    Extension(actor): Extension<AuthUser>,
    Path(id): Path<String>,
) -> Result<Json<serde_json::Value>, ApiError> {
    if actor.id == id {
        return Err(ApiError::bad_request(
            "self_lockout",
            "You cannot delete your own account",
        ));
    }

    sqlx::query(
        "UPDATE sessions SET revoked_at = datetime('now') \
         WHERE user_id = ?1 AND revoked_at IS NULL",
    )
    .bind(&id)
    .execute(&state.pool)
    .await?;

    // ponytail: FK ON DELETE CASCADE already drops sessions/webdav_tokens rows;
    // the explicit revoke above only keeps the audit trail readable.
    let result = sqlx::query("DELETE FROM users WHERE id = ?1")
        .bind(&id)
        .execute(&state.pool)
        .await?;
    if result.rows_affected() == 0 {
        return Err(ApiError::not_found("User not found"));
    }

    tracing::info!("User deleted: {}", id);
    Ok(Json(json!({ "ok": true })))
}
