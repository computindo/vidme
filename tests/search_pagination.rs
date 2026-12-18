//! vidme-v020 tests: server-side search/filters, pagination envelope, /api/tags,
//! uploaded_by field and auth 401/403 — all through the REAL Rust router
//! (`routes::create_router` + `Router::oneshot`), no stubbed server.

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
    dir.push(format!("vidme-search-{}-{}", tag, uuid::Uuid::new_v4()));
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

async fn get(app: &Router, uri: &str) -> (StatusCode, Value) {
    let (status, _, body) = send(app, req("GET", uri, None, None)).await;
    (status, body)
}

/// Seed one video row with every field the filters care about.
#[allow(clippy::too_many_arguments)]
async fn seed_video(
    pool: &SqlitePool,
    id: &str,
    title: &str,
    folder_id: Option<&str>,
    is_portrait: i64,
    is_pinned: i64,
    tags: Option<&str>,
    created_at: &str,
    uploaded_by: Option<&str>,
) {
    sqlx::query(
        "INSERT INTO videos
         (id, title, filename, folder_id, size_bytes, is_portrait, is_pinned, status,
          has_480p, has_360p, has_storyboard, has_microclip, tags, uploaded_by, created_at)
         VALUES (?, ?, ?, ?, 1000, ?, ?, 'ready', 0, 0, 1, 1, ?, ?, ?)",
    )
    .bind(id)
    .bind(title)
    .bind(format!("{id}.mp4"))
    .bind(folder_id)
    .bind(is_portrait)
    .bind(is_pinned)
    .bind(tags)
    .bind(uploaded_by)
    .bind(created_at)
    .execute(pool)
    .await
    .unwrap();
}

async fn seed_users(pool: &SqlitePool, sem: &Arc<Semaphore>) {
    for (id, name, pass, role) in [
        ("u-admin", "admin", "adminpass123", "admin"),
        ("u-up", "uploader", "uploaderpass1", "uploader"),
    ] {
        let hash = hash_password(sem, pass).await.unwrap();
        sqlx::query(
            "INSERT INTO users (id, username, password_hash, role, is_active)
             VALUES (?, ?, ?, ?, 1)",
        )
        .bind(id)
        .bind(name)
        .bind(hash)
        .bind(role)
        .execute(pool)
        .await
        .unwrap();
    }
}

async fn login(app: &Router, username: &str, password: &str) -> String {
    let (status, _, body) = send(
        app,
        req(
            "POST",
            "/api/auth/login",
            Some(json!({"username": username, "password": password})),
            None,
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "login failed: {body}");
    body["token"].as_str().unwrap().to_string()
}

struct Fixture {
    pool: SqlitePool,
    app: Router,
    _dir: PathBuf,
}

async fn fixture() -> Fixture {
    let dir = temp_dir("base");
    let pool = db::init_pool(dir.join("t.sqlite").to_str().unwrap())
        .await
        .unwrap();
    let sem = Arc::new(Semaphore::new(3));
    seed_users(&pool, &sem).await;

    // folder f1
    sqlx::query("INSERT INTO folders (id, name) VALUES ('f1', 'Folder Satu')")
        .execute(&pool)
        .await
        .unwrap();

    seed_video(
        &pool,
        "v1",
        "Alpha Journey",
        Some("f1"),
        0,
        0,
        Some("travel,beach"),
        "2026-01-01 00:00:00",
        Some("u-admin"),
    )
    .await;
    seed_video(
        &pool,
        "v2",
        "beta journey",
        None,
        1,
        1,
        Some("beach,Trip"),
        "2026-01-02 00:00:00",
        Some("u-up"),
    )
    .await;
    seed_video(
        &pool,
        "v3",
        "Alpha Two",
        None,
        1,
        0,
        Some("travel"),
        "2026-01-03 00:00:00",
        Some("u-admin"),
    )
    .await;
    seed_video(
        &pool,
        "v4",
        "Gamma Sea Beach",
        Some("f1"),
        0,
        0,
        None,
        "2026-01-04 00:00:00",
        None,
    )
    .await;

    let app = build_app(pool.clone(), &dir);
    Fixture {
        pool,
        app,
        _dir: dir,
    }
}

#[tokio::test]
async fn search_and_filters_share_one_envelope() {
    let f = fixture().await;

    // q: case-insensitive substring, total reflects filter.
    let (status, body) = get(&f.app, "/api/videos?q=JOURNEY").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["total"], 2, "title search total: {body}");
    assert_eq!(body["items"].as_array().unwrap().len(), 2);
    assert_eq!(body["limit"], 50);
    assert_eq!(body["offset"], 0);

    // q + folder_id combined, AND semantics.
    let (_, body) = get(&f.app, "/api/videos?q=journey&folder_id=f1").await;
    assert_eq!(body["total"], 1);
    assert_eq!(body["items"][0]["id"], "v1");

    // pinned filter.
    let (_, body) = get(&f.app, "/api/videos?pinned=1").await;
    assert_eq!(body["total"], 1);
    assert_eq!(body["items"][0]["id"], "v2");

    // tag: exact comma-separated token, not a substring. "beach" hits v1+v2,
    // "beac" must hit nobody, "Trip" must match lowercase "trip" in v2.
    let (_, body) = get(&f.app, "/api/videos?tag=beach").await;
    assert_eq!(body["total"], 2, "tag beach: {body}");
    let (_, body) = get(&f.app, "/api/videos?tag=beac").await;
    assert_eq!(body["total"], 0, "partial tag must not match: {body}");
    let (_, body) = get(&f.app, "/api/videos?tag=Trip").await;
    assert_eq!(body["total"], 1);
    assert_eq!(body["items"][0]["id"], "v2");

    // orientation filters.
    let (_, body) = get(&f.app, "/api/videos?orientation=portrait").await;
    assert_eq!(body["total"], 2);
    let (_, body) = get(&f.app, "/api/videos?orientation=landscape").await;
    assert_eq!(body["total"], 2);

    // uncategorized = folder_id IS NULL.
    let (_, body) = get(&f.app, "/api/videos?uncategorized=1").await;
    assert_eq!(body["total"], 2);

    // sort=recent -> newest first regardless of pinned; default -> pinned first.
    let (_, body) = get(&f.app, "/api/videos?sort=recent").await;
    let ids: Vec<&str> = body["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, vec!["v4", "v3", "v2", "v1"]);
    let (_, body) = get(&f.app, "/api/videos").await;
    assert_eq!(body["items"][0]["id"], "v2", "pinned first by default");

    // uploaded_by present on every item (null allowed).
    let (_, body) = get(&f.app, "/api/videos").await;
    for item in body["items"].as_array().unwrap() {
        assert!(
            item.as_object().unwrap().contains_key("uploaded_by"),
            "uploaded_by missing: {item}"
        );
    }

    // offset paging: limit=2&offset=2 yields the tail of the same sorted set.
    let (_, body) = get(&f.app, "/api/videos?limit=2&offset=2&sort=recent").await;
    assert_eq!(body["limit"], 2);
    assert_eq!(body["offset"], 2);
    let ids: Vec<&str> = body["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, vec!["v2", "v1"]);
}

#[tokio::test]
async fn tags_endpoint_is_public_and_counts_tokens() {
    let f = fixture().await;

    let (status, body) = get(&f.app, "/api/tags").await;
    assert_eq!(status, StatusCode::OK, "public read: {body}");
    let arr = body.as_array().expect("array body");
    // travel x2 (v1,v3), beach x2 (v1,v2), trip x1 (v2)
    let travel = arr
        .iter()
        .find(|t| t["tag"] == "travel")
        .unwrap_or_else(|| panic!("travel missing: {body}"));
    let beach = arr.iter().find(|t| t["tag"] == "beach").unwrap();
    let trip = arr.iter().find(|t| t["tag"] == "trip").unwrap();
    assert_eq!(travel["count"], 2);
    assert_eq!(beach["count"], 2);
    assert_eq!(trip["count"], 1);
    assert_eq!(arr.len(), 3, "distinct tags only: {body}");
    // sorted by count desc then name asc
    assert!(arr[0]["count"].as_i64().unwrap() >= arr[2]["count"].as_i64().unwrap());
}

#[tokio::test]
async fn invalid_filter_and_auth_guards() {
    let f = fixture().await;

    // Unknown orientation -> 400 invalid_filter.
    let (status, body) = get(&f.app, "/api/videos?orientation=diagonal").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["code"], "invalid_filter");

    // Unknown sort -> 400 invalid_filter.
    let (status, body) = get(&f.app, "/api/videos?sort=oldest").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["code"], "invalid_filter");

    // Private write without a session -> 401 JSON.
    let (status, _, body) = send(
        &f.app,
        req("POST", "/api/folders", Some(json!({"name": "x"})), None),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(body["code"], "unauthorized");

    // Uploader may not touch a video owned by admin -> 403.
    let token = login(&f.app, "uploader", "uploaderpass1").await;
    let (status, _, body) = send(
        &f.app,
        req(
            "PATCH",
            "/api/videos/v1",
            Some(json!({"title": "hijack"})),
            Some(&token),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN, "403 expected: {body}");
    assert_eq!(body["code"], "forbidden");

    // Admin can still patch it; the row keeps its title otherwise.
    let admin_token = login(&f.app, "admin", "adminpass123").await;
    let (status, _, _) = send(
        &f.app,
        req(
            "PATCH",
            "/api/videos/v1",
            Some(json!({"title": "Alpha Journey 2"})),
            Some(&admin_token),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    // Ensure the fixture DB stayed coherent (uploader owns v2).
    let owner: Option<String> =
        sqlx::query_scalar("SELECT uploaded_by FROM videos WHERE id = 'v2'")
            .fetch_one(&f.pool)
            .await
            .unwrap();
    assert_eq!(owner.as_deref(), Some("u-up"));
}
