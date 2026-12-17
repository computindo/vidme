use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use axum::Router;
use sqlx::SqlitePool;
use std::path::{Path, PathBuf};
use tokio::sync::mpsc;
use tower::ServiceExt;
use vidme_backend::config::Config;
use vidme_backend::db;
use vidme_backend::routes;
use vidme_backend::state::AppState;

fn temp_dir(tag: &str) -> PathBuf {
    let mut dir = std::env::temp_dir();
    dir.push(format!("vidme-stream-{}-{}", tag, uuid::Uuid::new_v4()));
    std::fs::create_dir_all(dir.join("transcoded")).unwrap();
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

async fn get(
    app: &Router,
    uri: &str,
    range: Option<&str>,
) -> (StatusCode, axum::http::HeaderMap, Vec<u8>) {
    let mut builder = Request::builder().method("GET").uri(uri);
    if let Some(r) = range {
        builder = builder.header(header::RANGE, r);
    }
    let resp = app
        .clone()
        .oneshot(builder.body(Body::empty()).unwrap())
        .await
        .unwrap();
    let status = resp.status();
    let headers = resp.headers().clone();
    let bytes = axum::body::to_bytes(resp.into_body(), usize::MAX)
        .await
        .unwrap()
        .to_vec();
    (status, headers, bytes)
}

#[tokio::test]
async fn invalid_ids_and_traversal_are_rejected() {
    let dir = temp_dir("ids");
    let pool = db::init_pool(dir.join("t.sqlite").to_str().unwrap())
        .await
        .unwrap();
    let app = build_app(pool.clone(), &dir);

    // Not a UUID -> 400 JSON contract, even with a traversal-looking payload.
    for uri in [
        "/stream/not-a-uuid",
        "/stream/..%2F..%2Fetc%2Fpasswd",
        "/thumb/..%2Fsecret",
        "/storyboard/..%2F..%2Fx",
        "/clip/..%2F..%2Fx",
    ] {
        let (status, _, bytes) = get(&app, uri, None).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "uri {uri}");
        let value: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(value["code"], "invalid_id", "uri {uri}");
    }

    // Valid UUID that does not exist -> 404.
    let missing = uuid::Uuid::new_v4();
    let (status, _, _) = get(&app, &format!("/stream/{}", missing), None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    pool.close().await;
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn range_requests_are_clamped_and_zero_size_is_416() {
    let dir = temp_dir("range");
    let pool = db::init_pool(dir.join("t.sqlite").to_str().unwrap())
        .await
        .unwrap();
    let app = build_app(pool.clone(), &dir);

    // 10-byte video.
    let id = uuid::Uuid::new_v4();
    std::fs::write(
        dir.join("transcoded").join(format!("{}.mp4", id)),
        b"0123456789",
    )
    .unwrap();

    let (status, headers, body) = get(&app, &format!("/stream/{}", id), Some("bytes=0-3")).await;
    assert_eq!(status, StatusCode::PARTIAL_CONTENT);
    assert_eq!(body, b"0123");
    assert_eq!(
        headers
            .get(header::CONTENT_RANGE)
            .unwrap()
            .to_str()
            .unwrap(),
        "bytes 0-3/10"
    );

    // Open-ended range clamps to file_size - 1.
    let (status, _, body) = get(&app, &format!("/stream/{}", id), Some("bytes=8-")).await;
    assert_eq!(status, StatusCode::PARTIAL_CONTENT);
    assert_eq!(body, b"89");

    // Suffix range (last 4 bytes).
    let (status, _, body) = get(&app, &format!("/stream/{}", id), Some("bytes=-4")).await;
    assert_eq!(status, StatusCode::PARTIAL_CONTENT);
    assert_eq!(body, b"6789");

    // Start beyond the end -> 416.
    let (status, _, _) = get(&app, &format!("/stream/{}", id), Some("bytes=50-60")).await;
    assert_eq!(status, StatusCode::RANGE_NOT_SATISFIABLE);

    // Zero-byte file must not underflow.
    let empty = uuid::Uuid::new_v4();
    std::fs::write(dir.join("transcoded").join(format!("{}.mp4", empty)), b"").unwrap();
    let (status, _, _) = get(&app, &format!("/stream/{}", empty), Some("bytes=0-")).await;
    assert_eq!(status, StatusCode::RANGE_NOT_SATISFIABLE);

    pool.close().await;
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn download_sanitizes_control_chars_in_title() {
    let dir = temp_dir("dl");
    let pool = db::init_pool(dir.join("t.sqlite").to_str().unwrap())
        .await
        .unwrap();
    let app = build_app(pool.clone(), &dir);

    let id = uuid::Uuid::new_v4().to_string();
    sqlx::query("INSERT INTO videos (id, title, filename, status) VALUES (?, ?, ?, 'ready')")
        .bind(&id)
        .bind("evil\r\nX-Injected: 1")
        .bind("x.mp4")
        .execute(&pool)
        .await
        .unwrap();
    std::fs::write(dir.join("transcoded").join(format!("{}.mp4", id)), b"abcd").unwrap();

    let (status, headers, body) = get(&app, &format!("/download/{}", id), None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, b"abcd");
    let disposition = headers
        .get(header::CONTENT_DISPOSITION)
        .expect("content-disposition")
        .to_str()
        .expect("header must be valid ASCII without CR/LF");
    assert!(!disposition.contains('\n') && !disposition.contains('\r'));

    pool.close().await;
    let _ = std::fs::remove_dir_all(&dir);
}
