use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use axum::Router;
use serde_json::json;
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
    dir.push(format!("vidme-tus-{}-{}", tag, uuid::Uuid::new_v4()));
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

async fn login(app: &Router) -> String {
    let request = Request::builder()
        .method("POST")
        .uri("/api/auth/login")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(
            json!({"username": "uploader1", "password": "uploaderpass"}).to_string(),
        ))
        .unwrap();
    let resp = app.clone().oneshot(request).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let bytes = axum::body::to_bytes(resp.into_body(), usize::MAX)
        .await
        .unwrap();
    let value: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    value["token"].as_str().unwrap().to_string()
}

async fn create_upload(app: &Router, token: &str, length: u32, title_b64: &str) -> String {
    let request = Request::builder()
        .method("POST")
        .uri("/api/upload/tus")
        .header(header::AUTHORIZATION, format!("Bearer {}", token))
        .header("upload-length", length.to_string())
        .header("upload-metadata", format!("title {}", title_b64))
        .body(Body::empty())
        .unwrap();
    let resp = app.clone().oneshot(request).await.unwrap();
    assert_eq!(resp.status(), StatusCode::CREATED);
    resp.headers()
        .get(header::LOCATION)
        .unwrap()
        .to_str()
        .unwrap()
        .to_string()
}

fn patch_req(uri: &str, token: &str, offset: u32, body: &'static [u8]) -> Request<Body> {
    Request::builder()
        .method("PATCH")
        .uri(uri)
        .header(header::AUTHORIZATION, format!("Bearer {}", token))
        .header("upload-offset", offset.to_string())
        .header(header::CONTENT_TYPE, "application/offset+octet-stream")
        .body(Body::from(body))
        .unwrap()
}

async fn head_offset(app: &Router, uri: &str, token: &str) -> (StatusCode, Option<u64>) {
    let request = Request::builder()
        .method("HEAD")
        .uri(uri)
        .header(header::AUTHORIZATION, format!("Bearer {}", token))
        .body(Body::empty())
        .unwrap();
    let resp = app.clone().oneshot(request).await.unwrap();
    let status = resp.status();
    let offset = resp
        .headers()
        .get("upload-offset")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.parse::<u64>().ok());
    (status, offset)
}

#[tokio::test]
async fn offset_persists_in_sqlite_across_restart() {
    let dir = temp_dir("restart");
    let pool = db::init_pool(dir.join("t.sqlite").to_str().unwrap())
        .await
        .unwrap();
    let sem = Arc::new(Semaphore::new(3));
    let hash = hash_password(&sem, "uploaderpass").await.unwrap();
    sqlx::query(
        "INSERT INTO users (id, username, password_hash, role, is_active) VALUES ('u-up', 'uploader1', ?, 'uploader', 1)",
    )
    .bind(hash)
    .execute(&pool)
    .await
    .unwrap();

    let app = build_app(pool.clone(), &dir);
    let token = login(&app).await;

    // "first" base64 = Zmlyc3Q=
    let location = create_upload(&app, &token, 16, "Zmlyc3Q=").await;
    let (status, offset) = head_offset(&app, &location, &token).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(offset, Some(0));

    let resp = app
        .clone()
        .oneshot(patch_req(&location, &token, 0, b"abcd"))
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::NO_CONTENT);
    let (_, offset) = head_offset(&app, &location, &token).await;
    assert_eq!(offset, Some(4));

    // "restart": new AppState/router over the same DB + storage directory.
    let app2 = build_app(pool.clone(), &dir);
    let (status, offset) = head_offset(&app2, &location, &token).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(offset, Some(4), "offset must come from SQLite, not RAM");

    // Continue from the restored offset.
    let resp = app2
        .clone()
        .oneshot(patch_req(&location, &token, 4, b"efgh"))
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::NO_CONTENT);
    let (_, offset) = head_offset(&app2, &location, &token).await;
    assert_eq!(offset, Some(8));

    // Invalid upload id -> 400 JSON contract.
    let bad = Request::builder()
        .method("PATCH")
        .uri("/api/upload/tus/not-a-uuid")
        .header(header::AUTHORIZATION, format!("Bearer {}", token))
        .header("upload-offset", "0")
        .body(Body::from("x"))
        .unwrap();
    let resp = app2.clone().oneshot(bad).await.unwrap();
    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
    let bytes = axum::body::to_bytes(resp.into_body(), usize::MAX)
        .await
        .unwrap();
    let value: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(value["code"], "invalid_upload_id");

    pool.close().await;
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn concurrent_patch_same_offset_is_serialized() {
    let dir = temp_dir("race");
    let pool = db::init_pool(dir.join("t.sqlite").to_str().unwrap())
        .await
        .unwrap();
    let sem = Arc::new(Semaphore::new(3));
    let hash = hash_password(&sem, "uploaderpass").await.unwrap();
    sqlx::query(
        "INSERT INTO users (id, username, password_hash, role, is_active) VALUES ('u-up2', 'uploader1', ?, 'uploader', 1)",
    )
    .bind(hash)
    .execute(&pool)
    .await
    .unwrap();

    let app = build_app(pool.clone(), &dir);
    let token = login(&app).await;
    // "second" base64 = c2Vjb25k
    let location = create_upload(&app, &token, 16, "c2Vjb25k").await;

    let (a, b) = tokio::join!(
        app.clone()
            .oneshot(patch_req(&location, &token, 0, b"1111")),
        app.clone()
            .oneshot(patch_req(&location, &token, 0, b"2222")),
    );
    let mut statuses = vec![a.unwrap().status(), b.unwrap().status()];
    statuses.sort_by_key(|s| s.as_u16());
    assert_eq!(
        statuses,
        vec![StatusCode::NO_CONTENT, StatusCode::CONFLICT],
        "exactly one PATCH may win the offset"
    );

    // DB offset and chunk file length stay consistent at 4 bytes.
    let offset = sqlx::query_scalar::<_, i64>("SELECT offset FROM tus_uploads WHERE id = ?")
        .bind(location.trim_start_matches("/api/upload/tus/"))
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(offset, 4);

    pool.close().await;
    let _ = std::fs::remove_dir_all(&dir);
}
