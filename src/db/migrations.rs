use sqlx::{SqliteConnection, SqlitePool};

/// Baseline schema for a fresh database. Mirrors every column used by the
/// models so a brand-new install behaves the same as an upgraded one.
const BASELINE_TABLES: &str = r#"
CREATE TABLE IF NOT EXISTS folders (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    parent_id TEXT REFERENCES folders(id) ON DELETE SET NULL,
    created_at TEXT DEFAULT CURRENT_TIMESTAMP
);
CREATE TABLE IF NOT EXISTS videos (
    id TEXT PRIMARY KEY,
    title TEXT NOT NULL,
    filename TEXT NOT NULL,
    folder_id TEXT REFERENCES folders(id) ON DELETE SET NULL,
    duration INTEGER,
    size_bytes INTEGER,
    width INTEGER,
    height INTEGER,
    is_portrait INTEGER NOT NULL DEFAULT 0,
    is_pinned INTEGER NOT NULL DEFAULT 0,
    status TEXT DEFAULT 'processing',
    has_480p INTEGER NOT NULL DEFAULT 0,
    has_360p INTEGER NOT NULL DEFAULT 0,
    has_storyboard INTEGER NOT NULL DEFAULT 0,
    has_microclip INTEGER NOT NULL DEFAULT 0,
    fps REAL,
    codec TEXT,
    tags TEXT,
    uploaded_by TEXT REFERENCES users(id) ON DELETE SET NULL,
    created_at TEXT DEFAULT CURRENT_TIMESTAMP
);
CREATE TABLE IF NOT EXISTS albums (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    description TEXT,
    cover_video_id TEXT REFERENCES videos(id) ON DELETE SET NULL,
    cover_image TEXT,
    created_at TEXT DEFAULT CURRENT_TIMESTAMP
);
CREATE TABLE IF NOT EXISTS album_videos (
    album_id TEXT REFERENCES albums(id) ON DELETE CASCADE,
    video_id TEXT REFERENCES videos(id) ON DELETE CASCADE,
    added_at TEXT DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY (album_id, video_id)
);
CREATE TABLE IF NOT EXISTS users (
    id TEXT PRIMARY KEY,
    username TEXT NOT NULL UNIQUE,
    password_hash TEXT NOT NULL,
    role TEXT NOT NULL DEFAULT 'uploader',
    is_active INTEGER NOT NULL DEFAULT 1,
    created_at TEXT DEFAULT CURRENT_TIMESTAMP
);
CREATE TABLE IF NOT EXISTS sessions (
    id TEXT PRIMARY KEY,
    user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    token_hash TEXT NOT NULL UNIQUE,
    device_name TEXT,
    user_agent TEXT,
    is_trusted INTEGER NOT NULL DEFAULT 0,
    created_at TEXT DEFAULT CURRENT_TIMESTAMP,
    last_seen_at TEXT,
    expires_at TEXT NOT NULL,
    revoked_at TEXT
);
CREATE TABLE IF NOT EXISTS webdav_tokens (
    id TEXT PRIMARY KEY,
    user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    token_hash TEXT NOT NULL UNIQUE,
    created_at TEXT DEFAULT CURRENT_TIMESTAMP,
    last_used_at TEXT,
    revoked_at TEXT
);
CREATE TABLE IF NOT EXISTS tus_uploads (
    id TEXT PRIMARY KEY,
    user_id TEXT REFERENCES users(id) ON DELETE SET NULL,
    upload_length INTEGER NOT NULL,
    offset INTEGER NOT NULL DEFAULT 0,
    title TEXT,
    folder_id TEXT,
    dup_key TEXT,
    created_at TEXT DEFAULT CURRENT_TIMESTAMP,
    updated_at TEXT DEFAULT CURRENT_TIMESTAMP
);
"#;

const INDEXES: &str = r#"
CREATE INDEX IF NOT EXISTS idx_videos_folder_id ON videos(folder_id);
CREATE INDEX IF NOT EXISTS idx_videos_status ON videos(status);
CREATE INDEX IF NOT EXISTS idx_videos_created_at ON videos(created_at);
CREATE INDEX IF NOT EXISTS idx_videos_is_pinned ON videos(is_pinned);
CREATE INDEX IF NOT EXISTS idx_folders_parent_id ON folders(parent_id);
CREATE INDEX IF NOT EXISTS idx_album_videos_video_id ON album_videos(video_id);
CREATE INDEX IF NOT EXISTS idx_sessions_user_id ON sessions(user_id);
CREATE INDEX IF NOT EXISTS idx_sessions_token_hash ON sessions(token_hash);
CREATE INDEX IF NOT EXISTS idx_webdav_tokens_user_id ON webdav_tokens(user_id);
CREATE INDEX IF NOT EXISTS idx_webdav_tokens_token_hash ON webdav_tokens(token_hash);
CREATE INDEX IF NOT EXISTS idx_tus_uploads_updated_at ON tus_uploads(updated_at);
"#;

/// Run all pending migrations. Additive and idempotent: existing databases
/// upgrade in place, fresh databases receive the full baseline.
pub async fn run(pool: &SqlitePool) -> Result<(), sqlx::Error> {
    let version: i64 = sqlx::query_scalar("PRAGMA user_version")
        .fetch_one(pool)
        .await?;

    if version < 1 {
        migrate_v1(pool).await?;
    }

    Ok(())
}

async fn migrate_v1(pool: &SqlitePool) -> Result<(), sqlx::Error> {
    let mut tx = pool.begin().await?;
    sqlx::query(BASELINE_TABLES).execute(&mut *tx).await?;

    // Existing databases were created before some columns existed; add them
    // one by one instead of swallowing ALTER errors.
    for (column, decl) in [
        ("size_bytes", "INTEGER"),
        ("has_480p", "INTEGER NOT NULL DEFAULT 0"),
        ("has_360p", "INTEGER NOT NULL DEFAULT 0"),
        ("has_storyboard", "INTEGER NOT NULL DEFAULT 0"),
        ("has_microclip", "INTEGER NOT NULL DEFAULT 0"),
        ("is_pinned", "INTEGER NOT NULL DEFAULT 0"),
        ("fps", "REAL"),
        ("codec", "TEXT"),
        ("tags", "TEXT"),
        (
            "uploaded_by",
            "TEXT REFERENCES users(id) ON DELETE SET NULL",
        ),
    ] {
        ensure_column(&mut tx, "videos", column, decl).await?;
    }
    ensure_column(&mut tx, "folders", "parent_id", "TEXT").await?;

    sqlx::query(INDEXES).execute(&mut *tx).await?;
    tx.commit().await?;

    sqlx::query("PRAGMA user_version = 1").execute(pool).await?;
    Ok(())
}

async fn ensure_column(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    table: &str,
    column: &str,
    decl: &str,
) -> Result<(), sqlx::Error> {
    let columns: Vec<(i64, String, String, i64, Option<String>, i64)> =
        sqlx::query_as(&format!("PRAGMA table_info({})", table))
            .fetch_all(&mut **tx)
            .await?;
    let exists = columns
        .iter()
        .any(|info| info.1.eq_ignore_ascii_case(column));
    if !exists {
        sqlx::query(&format!(
            "ALTER TABLE {} ADD COLUMN {} {}",
            table, column, decl
        ))
        .execute(&mut **tx)
        .await?;
    }
    Ok(())
}

/// Helper for tests: list column names of a table.
pub async fn table_columns(
    conn: &mut SqliteConnection,
    table: &str,
) -> Result<Vec<String>, sqlx::Error> {
    let columns: Vec<(i64, String, String, i64, Option<String>, i64)> =
        sqlx::query_as(&format!("PRAGMA table_info({})", table))
            .fetch_all(&mut *conn)
            .await?;
    Ok(columns.into_iter().map(|info| info.1).collect())
}
