use sqlx::SqlitePool;
use std::path::PathBuf;
use vidme_backend::db;
use vidme_backend::db::migrations;

fn temp_path(tag: &str) -> PathBuf {
    let mut path = std::env::temp_dir();
    path.push(format!("vidme-{}-{}.sqlite", tag, uuid::Uuid::new_v4()));
    path
}

async fn fresh_pool(tag: &str) -> (SqlitePool, PathBuf) {
    let path = temp_path(tag);
    let pool = db::init_pool(path.to_str().unwrap()).await.unwrap();
    (pool, path)
}

async fn columns(pool: &SqlitePool, table: &str) -> Vec<String> {
    let mut conn = pool.acquire().await.unwrap();
    migrations::table_columns(&mut conn, table).await.unwrap()
}

async fn names(pool: &SqlitePool, kind: &str) -> Vec<String> {
    sqlx::query_scalar::<_, String>("SELECT name FROM sqlite_master WHERE type = ?")
        .bind(kind)
        .fetch_all(pool)
        .await
        .unwrap()
}

#[tokio::test]
async fn fresh_database_gets_full_schema_and_indexes() {
    let (pool, path) = fresh_pool("fresh").await;

    let version: i64 = sqlx::query_scalar("PRAGMA user_version")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(version, 1);

    let video_cols = columns(&pool, "videos").await;
    for expected in [
        "size_bytes",
        "has_480p",
        "has_360p",
        "has_storyboard",
        "has_microclip",
        "is_pinned",
        "fps",
        "codec",
        "tags",
        "uploaded_by",
    ] {
        assert!(
            video_cols.iter().any(|c| c == expected),
            "videos missing column {expected}: {video_cols:?}"
        );
    }

    let tables = names(&pool, "table").await;
    for expected in ["users", "sessions", "webdav_tokens", "tus_uploads"] {
        assert!(
            tables.iter().any(|t| t == expected),
            "missing table {expected}"
        );
    }

    let indexes = names(&pool, "index").await;
    for expected in [
        "idx_videos_folder_id",
        "idx_videos_status",
        "idx_videos_created_at",
        "idx_videos_is_pinned",
        "idx_folders_parent_id",
        "idx_album_videos_video_id",
    ] {
        assert!(
            indexes.iter().any(|i| i == expected),
            "missing index {expected}"
        );
    }

    // Fresh DB can insert a video (the legacy init_tables path could not).
    let id = uuid::Uuid::new_v4().to_string();
    db::videos::insert_video(&pool, &id, "Fresh", "fresh.mp4", None, 1024)
        .await
        .unwrap();
    let stored = db::videos::get_video(&pool, &id).await.unwrap().unwrap();
    assert_eq!(stored.size_bytes, Some(1024));

    // Running migrations again is a no-op.
    migrations::run(&pool).await.unwrap();
    let version_after: i64 = sqlx::query_scalar("PRAGMA user_version")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(version_after, 1);

    pool.close().await;
    let _ = std::fs::remove_file(path);
}

#[tokio::test]
async fn legacy_database_is_upgraded_in_place() {
    let path = temp_path("legacy");
    {
        use sqlx::sqlite::SqliteConnectOptions;
        use std::str::FromStr;
        let options = SqliteConnectOptions::from_str(&format!("sqlite://{}", path.display()))
            .unwrap()
            .create_if_missing(true);
        let pool = SqlitePool::connect_with(options).await.unwrap();
        // Old schema: no size_bytes / has_480p / has_360p / uploaded_by.
        sqlx::query(
            "CREATE TABLE videos (
                id TEXT PRIMARY KEY,
                title TEXT NOT NULL,
                filename TEXT NOT NULL,
                duration INTEGER,
                width INTEGER,
                height INTEGER,
                is_portrait INTEGER DEFAULT 0,
                fps REAL,
                codec TEXT,
                folder_id TEXT,
                is_pinned INTEGER DEFAULT 0,
                has_storyboard INTEGER DEFAULT 0,
                has_microclip INTEGER DEFAULT 0,
                status TEXT DEFAULT 'processing',
                created_at TEXT DEFAULT CURRENT_TIMESTAMP
            )",
        )
        .execute(&pool)
        .await
        .unwrap();
        sqlx::query("INSERT INTO videos (id, title, filename) VALUES ('old-1', 'Old', 'old.mp4')")
            .execute(&pool)
            .await
            .unwrap();
        pool.close().await;
    }

    let pool = db::init_pool(path.to_str().unwrap()).await.unwrap();
    let video_cols = columns(&pool, "videos").await;
    for expected in ["size_bytes", "has_480p", "has_360p", "uploaded_by", "tags"] {
        assert!(
            video_cols.iter().any(|c| c == expected),
            "upgrade missed {expected}"
        );
    }
    // Existing row survives and model-level selects work.
    let old = db::videos::get_video(&pool, "old-1")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(old.title, "Old");
    let version: i64 = sqlx::query_scalar("PRAGMA user_version")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(version, 1);

    pool.close().await;
    let _ = std::fs::remove_file(path);
}
