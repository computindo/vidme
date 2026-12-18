use std::convert::Infallible;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};

use axum::extract::{ConnectInfo, FromRequestParts, Request, State};
use axum::http::request::Parts;
use axum::http::Method;
use axum::middleware::Next;
use axum::response::Response;

use crate::auth::{session, AuthUser, Role};
use crate::error::ApiError;
use crate::state::AppState;

/// Client IP taken from the transport socket. Falls back to loopback when the
/// server was not started with connect-info (tests, embedded use).
pub struct ClientIp(pub IpAddr);

impl ClientIp {
    fn from_extensions(extensions: &axum::http::Extensions) -> IpAddr {
        extensions
            .get::<ConnectInfo<SocketAddr>>()
            .map(|ConnectInfo(addr)| addr.ip())
            .unwrap_or(IpAddr::V4(Ipv4Addr::LOCALHOST))
    }
}

#[axum::async_trait]
impl<S> FromRequestParts<S> for ClientIp
where
    S: Send + Sync,
{
    type Rejection = Infallible;

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, Self::Rejection> {
        Ok(ClientIp(Self::from_extensions(&parts.extensions)))
    }
}

/// True for the endpoints that stay readable without a session
/// (Public Read / Private Write policy).
fn is_public_read(method: &Method, path: &str) -> bool {
    if method != Method::GET && method != Method::HEAD {
        return false;
    }

    const ASSET_PREFIXES: [&str; 6] = [
        "/stream/",
        "/thumb/",
        "/storyboard/",
        "/clip/",
        "/cover-image/",
        "/download/",
    ];
    if ASSET_PREFIXES.iter().any(|prefix| path.starts_with(prefix)) {
        return true;
    }

    path == "/api/videos"
        || path.starts_with("/api/videos/")
        || path == "/api/suggestions"
        || path == "/api/tags"
        || path == "/api/folders"
        || path == "/api/albums"
        || path.starts_with("/api/albums/")
        || path == "/api/events"
}

fn is_admin_path(path: &str) -> bool {
    path == "/api/admin" || path.starts_with("/api/admin/")
}

/// Session gate for every private route.
///
/// Always allowed: public reads, `/webdav*` (own Basic token auth),
/// `/api/auth/login`, `/api/auth/logout`, and `POST /api/videos/bulk-download`
/// when the per-IP bulk limiter allows it. Everything else under `/api/*` needs
/// a live session; `/api/admin/*` additionally needs role Admin.
pub async fn require_auth(
    State(state): State<AppState>,
    mut req: Request,
    next: Next,
) -> Result<Response, ApiError> {
    let method = req.method().clone();
    let path = req.uri().path().to_string();

    // WebDAV authenticates itself with Basic <username>:<token>.
    if path == "/webdav" || path.starts_with("/webdav/") {
        return Ok(next.run(req).await);
    }

    // Login/logout must be reachable before a session exists (logout revokes
    // whatever token the caller presents, if any).
    if path == "/api/auth/login" || path == "/api/auth/logout" {
        return Ok(next.run(req).await);
    }

    if is_public_read(&method, &path) {
        return Ok(next.run(req).await);
    }

    // Bulk download stays session-less but is IP rate limited.
    if method == Method::POST && path == "/api/videos/bulk-download" {
        let ip = ClientIp::from_extensions(req.extensions());
        if !state.bulk_download_limiter.check(ip) {
            return Err(ApiError::too_many_requests(
                "Bulk download rate limit exceeded",
            ));
        }
        return Ok(next.run(req).await);
    }

    // Non-/api paths (static assets, streams, downloads) are never session gated.
    if !path.starts_with("/api/") {
        return Ok(next.run(req).await);
    }

    let token = session::token_from_headers(req.headers())
        .ok_or_else(|| ApiError::unauthorized("Authentication required"))?;

    let user = session::lookup_session(&state.pool, &token, state.config.trust_device_days)
        .await?
        .ok_or_else(|| ApiError::unauthorized("Session expired or invalid"))?;

    if is_admin_path(&path) && user.role != Role::Admin {
        return Err(ApiError::forbidden("Admin role required"));
    }

    req.extensions_mut().insert(user);
    Ok(next.run(req).await)
}

/// Convenience alias used by handlers/tests that want the same 403 rule.
pub fn ensure_admin(user: &AuthUser) -> Result<(), ApiError> {
    if user.role == Role::Admin {
        Ok(())
    } else {
        Err(ApiError::forbidden("Admin role required"))
    }
}
