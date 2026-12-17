use axum::body::Body;
use axum::http::{header, HeaderMap, Request, StatusCode};
use axum::Router;
use serde_json::{json, Value};
use sqlx::SqlitePool;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::sync::{mpsc, Semaphore};
use tower::ServiceExt;
use vidme_backend::auth::password::hash_password;
use vidme_backend::config::Config;
use vidme_backend::db;
use vidme_backend::routes;
use vidme_backend::state::AppState;

fn temp_dir(tag: &str) -> PathBuf {
    let mut dir = std::env::temp_dir();
    dir.push(format!("vidme-auth-{}-{}", tag, uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn build_app(pool: SqlitePool, dir: &Path) -> Router {
    let config = Config {
        port: 0,
        storage_path: dir.to_str().unwrap().to_string(),
        cors_allowed_origins: Vec::new(),
        admin_user: None,
        admin_pass: None,
        session_ttl_hours: 24,
        trust_device_days: 90,
    };
    let (tx, rx) = mpsc::channel(8);
    std::mem::forget(rx);
    let (state, sse) = AppState::new(pool, config, tx);
    std::mem::forget(sse);
    routes::create_router(state)
}

fn req(method: &str, uri: &str, body: Option<Value>, bearer: Option<&str>) -> Request<Body> {
    let mut builder = Request::builder().method(method).uri(uri);
    if let Some(token) = bearer {
        builder = builder.header(header::AUTHORIZATION, format!("Bearer {}", token));
    }
    match body {
        Some(v) => builder
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(v.to_string()))
            .unwrap(),
        None => builder.body(Body::empty()).unwrap(),
    }
}

async fn send(app: &Router, request: Request<Body>) -> (StatusCode, HeaderMap, Value) {
    let resp = app.clone().oneshot(request).await.unwrap();
    let status = resp.status();
    let headers = resp.headers().clone();
    let bytes = axum::body::to_bytes(resp.into_body(), usize::MAX)
        .await
        .unwrap();
    let value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, headers, value)
}

async fn seed_admin(pool: &SqlitePool, sem: &Arc<Semaphore>) {
    let hash = hash_password(sem, "adminpass123").await.unwrap();
    sqlx::query(
        "INSERT INTO users (id, username, password_hash, role, is_active) VALUES ('u-admin', 'admin', ?, 'admin', 1)",
    )
    .bind(hash)
    .execute(pool)
    .await
    .unwrap();
}

#[tokio::test]
async fn public_read_private_write_and_roles() {
    let dir = temp_dir("flow");
    let pool = db::init_pool(dir.join("t.sqlite").to_str().unwrap())
        .await
        .unwrap();
    let sem = Arc::new(Semaphore::new(3));
    seed_admin(&pool, &sem).await;
    let app = build_app(pool.clone(), &dir);

    // Public read without session.
    let (status, _, body) = send(&app, req("GET", "/api/videos", None, None)).await;
    assert_eq!(status, StatusCode::OK);
    assert!(
        body.get("items").is_some(),
        "expected paginated page: {body}"
    );

    // Private write without session -> 401 JSON contract.
    let (status, _, body) = send(
        &app,
        req("POST", "/api/folders", Some(json!({"name": "x"})), None),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(body["code"], "unauthorized");

    // Wrong password rejected.
    let (status, _, _) = send(
        &app,
        req(
            "POST",
            "/api/auth/login",
            Some(json!({"username": "admin", "password": "nope"})),
            None,
        ),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    // Login sets an HttpOnly cookie and returns a bearer token.
    let (status, headers, body) = send(
        &app,
        req(
            "POST",
            "/api/auth/login",
            Some(json!({"username": "admin", "password": "adminpass123"})),
            None,
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let token = body["token"]
        .as_str()
        .expect("token in login response")
        .to_string();
    let set_cookie = headers
        .get(header::SET_COOKIE)
        .and_then(|v| v.to_str().ok())
        .expect("set-cookie header")
        .to_string();
    assert!(
        set_cookie.contains("HttpOnly"),
        "cookie flags: {set_cookie}"
    );

    // Bearer auth works.
    let (status, _, me) = send(&app, req("GET", "/api/auth/me", None, Some(&token))).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(me["username"], "admin");

    // Cookie auth works too.
    let cookie_pair = set_cookie.split(';').next().unwrap().to_string();
    let cookie_req = Request::builder()
        .method("GET")
        .uri("/api/auth/me")
        .header(header::COOKIE, cookie_pair)
        .body(Body::empty())
        .unwrap();
    let (status, _, _) = send(&app, cookie_req).await;
    assert_eq!(status, StatusCode::OK);

    // Authenticated write succeeds.
    let (status, _, _) = send(
        &app,
        req(
            "POST",
            "/api/folders",
            Some(json!({"name": "x"})),
            Some(&token),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);

    // Trusted device session is marked is_trusted.
    let (status, _, _) = send(
        &app,
        req(
            "POST",
            "/api/auth/login",
            Some(json!({"username": "admin", "password": "adminpass123", "trust_device": true})),
            None,
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let trusted: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM sessions WHERE is_trusted = 1")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(trusted, 1);

    // Admin creates an uploader; uploader cannot list admin users.
    let (status, _, _) = send(
        &app,
        req(
            "POST",
            "/api/admin/users",
            Some(json!({"username": "uploader1", "password": "uploaderpass", "role": "uploader"})),
            Some(&token),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let (status, _, body) = send(
        &app,
        req(
            "POST",
            "/api/auth/login",
            Some(json!({"username": "uploader1", "password": "uploaderpass"})),
            None,
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let uploader_token = body["token"].as_str().unwrap().to_string();
    let (status, _, _) = send(
        &app,
        req("GET", "/api/admin/users", None, Some(&uploader_token)),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    // Logout revokes the session.
    let (status, _, _) = send(&app, req("POST", "/api/auth/logout", None, Some(&token))).await;
    assert_eq!(status, StatusCode::OK);
    let (status, _, _) = send(&app, req("GET", "/api/auth/me", None, Some(&token))).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    pool.close().await;
    let _ = std::fs::remove_dir_all(&dir);
}
