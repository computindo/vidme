use std::fmt;
use std::str::FromStr;

pub mod middleware;
pub mod password;
pub mod rate_limit;
pub mod session;

/// Authenticated user identity attached to a request by the auth middleware.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthUser {
    pub id: String,
    pub username: String,
    pub role: Role,
}

/// Stored as text so new roles can be added without a schema rewrite.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Admin,
    Uploader,
}

impl Role {
    pub fn as_str(&self) -> &'static str {
        match self {
            Role::Admin => "admin",
            Role::Uploader => "uploader",
        }
    }
}

impl fmt::Display for Role {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for Role {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "admin" => Ok(Role::Admin),
            "uploader" => Ok(Role::Uploader),
            other => Err(format!("unknown role: {}", other)),
        }
    }
}

/// Verify a WebDAV Basic Auth credential pair (username + personal token).
/// Returns the owning user when the token is valid and not revoked.
pub async fn verify_webdav_token(
    pool: &sqlx::SqlitePool,
    username: &str,
    token: &str,
) -> Result<Option<AuthUser>, crate::error::ApiError> {
    let candidate = session::hash_token(token);

    // One user may hold several tokens; every hash is compared constant-time.
    let rows: Vec<(String, String, String, String, String)> = sqlx::query_as(
        "SELECT t.id, t.token_hash, u.id, u.username, u.role \
         FROM webdav_tokens t JOIN users u ON u.id = t.user_id \
         WHERE u.username = ?1 AND u.is_active = 1 AND t.revoked_at IS NULL",
    )
    .bind(username)
    .fetch_all(pool)
    .await?;

    for (token_id, token_hash, user_id, user_name, role) in rows {
        if !session::constant_time_eq(&token_hash, &candidate) {
            continue;
        }
        // Best effort: a failed timestamp update must not reject a valid token.
        let _ =
            sqlx::query("UPDATE webdav_tokens SET last_used_at = datetime('now') WHERE id = ?1")
                .bind(&token_id)
                .execute(pool)
                .await;

        let role = Role::from_str(&role).map_err(|_| crate::error::ApiError::internal())?;
        return Ok(Some(AuthUser {
            id: user_id,
            username: user_name,
            role,
        }));
    }

    Ok(None)
}
