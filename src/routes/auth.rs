use axum::{
    extract::{Path, State},
    http::{header, HeaderMap, HeaderValue},
    response::{IntoResponse, Response},
    Extension, Json,
};
use serde::Deserialize;
use serde_json::json;

use crate::auth::{middleware::ClientIp, password, session, session::WebdavTokenRow, AuthUser};
use crate::error::ApiError;
use crate::state::AppState;

#[derive(Deserialize)]
pub struct LoginPayload {
    pub username: String,
    pub password: String,
    /// Sliding trusted device: session survives for `trust_device_days`.
    #[serde(default)]
    pub trust_device: bool,
    #[serde(default)]
    pub device_name: Option<String>,
}

// POST /api/auth/login — session cookie for browsers, bearer token in the body
// for native clients. Rate limited per client IP.
pub async fn login(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    headers: HeaderMap,
    Json(payload): Json<LoginPayload>,
) -> Result<Response, ApiError> {
    if !state.login_limiter.check(ip) {
        return Err(ApiError::too_many_requests(
            "Too many login attempts, try again later",
        ));
    }

    let row: Option<(String, String, String, String, i64)> = sqlx::query_as(
        "SELECT id, username, password_hash, role, is_active FROM users WHERE username = ?1",
    )
    .bind(&payload.username)
    .fetch_optional(&state.pool)
    .await?;

    let Some((user_id, username, password_hash, role, is_active)) = row else {
        // Equalise the cost of unknown usernames with wrong passwords.
        let _ = password::hash_password(&state.argon_semaphore, &payload.password).await;
        return Err(ApiError::unauthorized("Invalid username or password"));
    };

    let verified =
        password::verify_password(&state.argon_semaphore, &payload.password, &password_hash)
            .await?;
    if !verified || is_active == 0 {
        return Err(ApiError::unauthorized("Invalid username or password"));
    }

    state.login_limiter.reset(ip);

    let user_agent = headers
        .get(header::USER_AGENT)
        .and_then(|value| value.to_str().ok())
        .map(|value| value.to_string());

    let (_, token) = session::create_session(
        &state.pool,
        &user_id,
        payload.device_name.as_deref(),
        user_agent.as_deref(),
        payload.trust_device,
        state.config.session_ttl_hours,
        state.config.trust_device_days,
    )
    .await?;

    let max_age = session::max_age_secs(
        payload.trust_device,
        state.config.session_ttl_hours,
        state.config.trust_device_days,
    );
    let cookie = HeaderValue::from_str(&session::session_cookie(&token, max_age))
        .map_err(|_| ApiError::internal())?;

    let mut response = Json(json!({
        "token": token,
        "expires_in": max_age,
        "user": { "id": user_id, "username": username, "role": role },
    }))
    .into_response();
    response.headers_mut().insert(header::SET_COOKIE, cookie);
    Ok(response)
}

// POST /api/auth/logout — revokes whatever token the caller presented and
// clears the cookie. Idempotent and reachable without a session.
pub async fn logout(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    if let Some(token) = session::token_from_headers(&headers) {
        session::revoke_session_by_token(&state.pool, &token).await?;
    }

    let clear =
        HeaderValue::from_str(&session::clear_cookie()).map_err(|_| ApiError::internal())?;
    let mut response = Json(json!({ "ok": true })).into_response();
    response.headers_mut().insert(header::SET_COOKIE, clear);
    Ok(response)
}

// GET /api/auth/me
pub async fn me(Extension(user): Extension<AuthUser>) -> Json<serde_json::Value> {
    Json(json!({
        "id": user.id,
        "username": user.username,
        "role": user.role.as_str(),
    }))
}

// GET /api/auth/sessions
pub async fn list_sessions(
    State(state): State<AppState>,
    Extension(user): Extension<AuthUser>,
) -> Result<Json<Vec<session::SessionRow>>, ApiError> {
    let rows = session::list_sessions(&state.pool, &user.id).await?;
    Ok(Json(rows))
}

// DELETE /api/auth/sessions/:id
pub async fn delete_session(
    State(state): State<AppState>,
    Extension(user): Extension<AuthUser>,
    Path(id): Path<String>,
) -> Result<Json<serde_json::Value>, ApiError> {
    if !session::revoke_session(&state.pool, &user.id, &id).await? {
        return Err(ApiError::not_found("Session not found"));
    }
    Ok(Json(json!({ "ok": true })))
}

// GET /api/auth/webdav-tokens
pub async fn list_webdav_tokens(
    State(state): State<AppState>,
    Extension(user): Extension<AuthUser>,
) -> Result<Json<Vec<WebdavTokenRow>>, ApiError> {
    let rows = session::list_webdav_tokens(&state.pool, &user.id).await?;
    Ok(Json(rows))
}

#[derive(Deserialize)]
pub struct CreateWebdavTokenPayload {
    pub name: String,
}

// POST /api/auth/webdav-tokens — the raw token is returned exactly once.
pub async fn create_webdav_token(
    State(state): State<AppState>,
    Extension(user): Extension<AuthUser>,
    Json(payload): Json<CreateWebdavTokenPayload>,
) -> Result<Response, ApiError> {
    let name = payload.name.trim().to_string();
    if name.is_empty() || name.len() > 100 {
        return Err(ApiError::bad_request(
            "invalid_name",
            "Token name must be 1..100 characters",
        ));
    }

    let (id, token) = session::create_webdav_token(&state.pool, &user.id, &name).await?;

    Ok((
        axum::http::StatusCode::CREATED,
        Json(json!({ "id": id, "name": name, "token": token })),
    )
        .into_response())
}

// DELETE /api/auth/webdav-tokens/:id
pub async fn delete_webdav_token(
    State(state): State<AppState>,
    Extension(user): Extension<AuthUser>,
    Path(id): Path<String>,
) -> Result<Json<serde_json::Value>, ApiError> {
    if !session::revoke_webdav_token(&state.pool, &user.id, &id).await? {
        return Err(ApiError::not_found("WebDAV token not found"));
    }
    Ok(Json(json!({ "ok": true })))
}
