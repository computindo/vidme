use super::models::{UpdateVideoPayload, Video, VideoMeta};
use sqlx::SqlitePool;

/// Hard ceiling for `?limit=` — one request must never dump an unbounded collection.
pub const MAX_PAGE_LIMIT: i64 = 500;
/// Page size used when the client does not ask for one.
pub const DEFAULT_PAGE_LIMIT: i64 = 50;

pub fn clamp_limit(limit: Option<i64>) -> i64 {
    match limit {
        Some(l) if l > 0 => l.min(MAX_PAGE_LIMIT),
        _ => DEFAULT_PAGE_LIMIT,
    }
}

pub fn clamp_offset(offset: Option<i64>) -> i64 {
    match offset {
        Some(o) if o > 0 => o,
        _ => 0,
    }
}

pub async fn list_videos(
    pool: &SqlitePool,
    folder_id: Option<&str>,
) -> Result<Vec<Video>, sqlx::Error> {
    match folder_id {
        Some(fid) => {
            sqlx::query_as::<_, Video>(
                "SELECT * FROM videos WHERE folder_id = ? ORDER BY is_pinned DESC, created_at DESC",
            )
            .bind(fid)
            .fetch_all(pool)
            .await
        }
        None => {
            sqlx::query_as::<_, Video>(
                "SELECT * FROM videos ORDER BY is_pinned DESC, created_at DESC",
            )
            .fetch_all(pool)
            .await
        }
    }
}

/// Paginated listing: returns `(items, total)` for the requested window.
pub async fn list_videos_page(
    pool: &SqlitePool,
    folder_id: Option<&str>,
    limit: i64,
    offset: i64,
) -> Result<(Vec<Video>, i64), sqlx::Error> {
    let limit = limit.clamp(1, MAX_PAGE_LIMIT);
    let offset = offset.max(0);

    match folder_id {
        Some(fid) => {
            let total: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM videos WHERE folder_id = ?")
                .bind(fid)
                .fetch_one(pool)
                .await?;
            let items = sqlx::query_as::<_, Video>(
                "SELECT * FROM videos WHERE folder_id = ?
                 ORDER BY is_pinned DESC, created_at DESC LIMIT ? OFFSET ?",
            )
            .bind(fid)
            .bind(limit)
            .bind(offset)
            .fetch_all(pool)
            .await?;
            Ok((items, total))
        }
        None => {
            let total: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM videos")
                .fetch_one(pool)
                .await?;
            let items = sqlx::query_as::<_, Video>(
                "SELECT * FROM videos ORDER BY is_pinned DESC, created_at DESC LIMIT ? OFFSET ?",
            )
            .bind(limit)
            .bind(offset)
            .fetch_all(pool)
            .await?;
            Ok((items, total))
        }
    }
}

pub async fn get_video(pool: &SqlitePool, id: &str) -> Result<Option<Video>, sqlx::Error> {
    sqlx::query_as::<_, Video>("SELECT * FROM videos WHERE id = ?")
        .bind(id)
        .fetch_optional(pool)
        .await
}

/// Outer `None` = no such video row; inner `None` = `uploaded_by IS NULL`
/// (rows created before the multi-user migration, or by the watcher).
pub async fn video_uploader(
    pool: &SqlitePool,
    id: &str,
) -> Result<Option<Option<String>>, sqlx::Error> {
    let row: Option<(Option<String>,)> =
        sqlx::query_as("SELECT uploaded_by FROM videos WHERE id = ?")
            .bind(id)
            .fetch_optional(pool)
            .await?;
    Ok(row.map(|r| r.0))
}

pub async fn find_recent_duplicate(
    pool: &SqlitePool,
    title: &str,
) -> Result<Option<Video>, sqlx::Error> {
    sqlx::query_as::<_, Video>(
        "SELECT * FROM videos WHERE title = ? AND (status = 'processing' OR (julianday('now') - julianday(created_at)) * 86400 < 600) LIMIT 1"
    )
    .bind(title)
    .fetch_optional(pool)
    .await
}

// vidme-webdav-dedup (05-12-26): kunci judul+ukuran untuk jalur WebDAV yang tak
// punya dedup sama sekali. Retry client setelah PUT pertama sukses-di-server
// (client lapor gagal krn timeout) membuat file identik kedua yang dulu selalu
// terimpor jadi baris ganda. Title+size sebagai kunci murah tanpa migrasi;
// upgrade path bila terbukti false-positive: kolom content_hash SHA-256.
pub async fn find_duplicate_by_title_size(
    pool: &SqlitePool,
    title: &str,
    size_bytes: i64,
) -> Result<Option<Video>, sqlx::Error> {
    sqlx::query_as::<_, Video>("SELECT * FROM videos WHERE title = ? AND size_bytes = ? LIMIT 1")
        .bind(title)
        .bind(size_bytes)
        .fetch_optional(pool)
        .await
}

pub async fn insert_video(
    pool: &SqlitePool,
    id: &str,
    title: &str,
    filename: &str,
    folder_id: Option<&str>,
    size_bytes: i64,
) -> Result<(), sqlx::Error> {
    insert_video_with_owner(pool, id, title, filename, folder_id, size_bytes, None).await
}

/// Same as `insert_video`, but stamps the owning user so role checks work.
pub async fn insert_video_with_owner(
    pool: &SqlitePool,
    id: &str,
    title: &str,
    filename: &str,
    folder_id: Option<&str>,
    size_bytes: i64,
    uploaded_by: Option<&str>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO videos (id, title, filename, folder_id, size_bytes, status, is_pinned, has_480p, has_360p, has_storyboard, has_microclip, uploaded_by)
         VALUES (?, ?, ?, ?, ?, 'processing', 0, 0, 0, 0, 0, ?)"
    )
    .bind(id)
    .bind(title)
    .bind(filename)
    .bind(folder_id)
    .bind(size_bytes)
    .bind(uploaded_by)
    .execute(pool)
    .await?;

    Ok(())
}

pub async fn update_video_metadata(
    pool: &SqlitePool,
    id: &str,
    meta: &VideoMeta,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE videos SET duration = ?, width = ?, height = ?, is_portrait = ?, fps = ? WHERE id = ?"
    )
    .bind(meta.duration)
    .bind(meta.width)
    .bind(meta.height)
    .bind(if meta.is_portrait { 1 } else { 0 })
    .bind(meta.fps)
    .bind(id)
    .execute(pool)
    .await?;

    Ok(())
}

pub async fn update_video_status(
    pool: &SqlitePool,
    id: &str,
    status: &str,
    size_bytes: Option<i64>,
) -> Result<(), sqlx::Error> {
    match size_bytes {
        Some(size) => {
            sqlx::query("UPDATE videos SET status = ?, size_bytes = ? WHERE id = ?")
                .bind(status)
                .bind(size)
                .bind(id)
                .execute(pool)
                .await?;
        }
        None => {
            sqlx::query("UPDATE videos SET status = ? WHERE id = ?")
                .bind(status)
                .bind(id)
                .execute(pool)
                .await?;
        }
    }
    Ok(())
}

pub async fn update_storyboard_status(
    pool: &SqlitePool,
    id: &str,
    has_storyboard: bool,
) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE videos SET has_storyboard = ? WHERE id = ?")
        .bind(if has_storyboard { 1 } else { 0 })
        .bind(id)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn update_microclip_status(
    pool: &SqlitePool,
    id: &str,
    has_microclip: bool,
) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE videos SET has_microclip = ? WHERE id = ?")
        .bind(if has_microclip { 1 } else { 0 })
        .bind(id)
        .execute(pool)
        .await?;
    Ok(())
}

/// Trim, lowercase and de-duplicate a comma separated tag string (order kept).
pub fn normalize_tags(raw: &str) -> String {
    let mut out: Vec<String> = Vec::new();
    for part in raw.split(',') {
        let tag = part.trim().to_lowercase();
        if tag.is_empty() || out.iter().any(|existing| existing == &tag) {
            continue;
        }
        out.push(tag);
    }
    out.join(",")
}

pub async fn update_video_details(
    pool: &SqlitePool,
    id: &str,
    payload: &UpdateVideoPayload,
) -> Result<Option<Video>, sqlx::Error> {
    // All field writes land in one transaction: a partial patch is never visible.
    let mut tx = pool.begin().await?;

    let current: Option<Video> = sqlx::query_as::<_, Video>("SELECT * FROM videos WHERE id = ?")
        .bind(id)
        .fetch_optional(&mut *tx)
        .await?;
    let Some(mut video) = current else {
        return Ok(None);
    };

    if let Some(ref title) = payload.title {
        let trimmed = title.trim();
        if !trimmed.is_empty() {
            sqlx::query("UPDATE videos SET title = ? WHERE id = ?")
                .bind(trimmed)
                .bind(id)
                .execute(&mut *tx)
                .await?;
            video.title = trimmed.to_string();
        }
    }

    if let Some(ref folder_opt) = payload.folder_id {
        match folder_opt {
            Some(fid) => {
                sqlx::query("UPDATE videos SET folder_id = ? WHERE id = ?")
                    .bind(fid)
                    .bind(id)
                    .execute(&mut *tx)
                    .await?;
                video.folder_id = Some(fid.clone());
            }
            None => {
                sqlx::query("UPDATE videos SET folder_id = NULL WHERE id = ?")
                    .bind(id)
                    .execute(&mut *tx)
                    .await?;
                video.folder_id = None;
            }
        }
    }

    // double option: Some(None) = explicit JSON null -> clear column; None = absent.
    if let Some(ref tags_opt) = payload.tags {
        let cleaned = tags_opt.as_deref().map(normalize_tags).unwrap_or_default();
        if cleaned.is_empty() {
            sqlx::query("UPDATE videos SET tags = NULL WHERE id = ?")
                .bind(id)
                .execute(&mut *tx)
                .await?;
            video.tags = None;
        } else {
            sqlx::query("UPDATE videos SET tags = ? WHERE id = ?")
                .bind(&cleaned)
                .bind(id)
                .execute(&mut *tx)
                .await?;
            video.tags = Some(cleaned);
        }
    }

    tx.commit().await?;
    Ok(Some(video))
}

pub async fn toggle_pin_video(
    pool: &SqlitePool,
    id: &str,
    is_pinned: Option<bool>,
) -> Result<Option<Video>, sqlx::Error> {
    match is_pinned {
        Some(pin) => {
            let res = sqlx::query("UPDATE videos SET is_pinned = ? WHERE id = ?")
                .bind(if pin { 1 } else { 0 })
                .bind(id)
                .execute(pool)
                .await?;
            if res.rows_affected() == 0 {
                return Ok(None);
            }
        }
        None => {
            // Atomic flip in SQL — no read-modify-write window between two tabs.
            let res = sqlx::query("UPDATE videos SET is_pinned = 1 - is_pinned WHERE id = ?")
                .bind(id)
                .execute(pool)
                .await?;
            if res.rows_affected() == 0 {
                return Ok(None);
            }
        }
    }

    get_video(pool, id).await
}

pub async fn delete_video(pool: &SqlitePool, id: &str) -> Result<bool, sqlx::Error> {
    let res = sqlx::query("DELETE FROM videos WHERE id = ?")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(res.rows_affected() > 0)
}

pub async fn get_suggestions(pool: &SqlitePool, limit: i64) -> Result<Vec<Video>, sqlx::Error> {
    sqlx::query_as::<_, Video>(
        "SELECT * FROM videos WHERE status = 'ready' AND is_pinned = 0 ORDER BY RANDOM() LIMIT ?",
    )
    .bind(limit)
    .fetch_all(pool)
    .await
}
