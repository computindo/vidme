use super::models::{Album, CreateAlbumPayload, UpdateAlbumPayload, Video};
use super::videos::MAX_PAGE_LIMIT;
use sqlx::SqlitePool;

/// SQLite caps bound parameters (999 on older builds); stay well below it and
/// split `IN (...)` lists instead of building one giant placeholder list.
const MAX_IDS_PER_QUERY: usize = 500;

pub async fn list_albums(pool: &SqlitePool) -> Result<Vec<Album>, sqlx::Error> {
    sqlx::query_as::<_, Album>(
        "SELECT a.id, a.name, a.description, a.cover_video_id, a.cover_image, a.created_at,
                COUNT(av.video_id) AS video_count
         FROM albums a
         LEFT JOIN album_videos av ON av.album_id = a.id
         GROUP BY a.id
         ORDER BY a.created_at DESC",
    )
    .fetch_all(pool)
    .await
}

pub async fn get_album(pool: &SqlitePool, id: &str) -> Result<Option<Album>, sqlx::Error> {
    sqlx::query_as::<_, Album>(
        "SELECT a.id, a.name, a.description, a.cover_video_id, a.cover_image, a.created_at,
                COUNT(av.video_id) AS video_count
         FROM albums a
         LEFT JOIN album_videos av ON av.album_id = a.id
         WHERE a.id = ?
         GROUP BY a.id",
    )
    .bind(id)
    .fetch_optional(pool)
    .await
}

pub async fn create_album(
    pool: &SqlitePool,
    id: &str,
    payload: &CreateAlbumPayload,
) -> Result<Album, sqlx::Error> {
    let mut tx = pool.begin().await?;

    sqlx::query("INSERT INTO albums (id, name, description, cover_video_id) VALUES (?, ?, ?, ?)")
        .bind(id)
        .bind(&payload.name)
        .bind(&payload.description)
        .bind(&payload.cover_video_id)
        .execute(&mut *tx)
        .await?;

    let created: Option<Album> = sqlx::query_as::<_, Album>(
        "SELECT a.id, a.name, a.description, a.cover_video_id, a.cover_image, a.created_at,
                COUNT(av.video_id) AS video_count
         FROM albums a
         LEFT JOIN album_videos av ON av.album_id = a.id
         WHERE a.id = ?
         GROUP BY a.id",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?;

    tx.commit().await?;

    created.ok_or(sqlx::Error::RowNotFound)
}

pub async fn update_album(
    pool: &SqlitePool,
    id: &str,
    payload: &UpdateAlbumPayload,
) -> Result<Option<Album>, sqlx::Error> {
    let mut tx = pool.begin().await?;

    let current: Option<Album> = sqlx::query_as::<_, Album>(
        "SELECT a.id, a.name, a.description, a.cover_video_id, a.cover_image, a.created_at,
                COUNT(av.video_id) AS video_count
         FROM albums a
         LEFT JOIN album_videos av ON av.album_id = a.id
         WHERE a.id = ?
         GROUP BY a.id",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(mut album) = current else {
        return Ok(None);
    };

    if let Some(ref name) = payload.name {
        let trimmed = name.trim();
        if !trimmed.is_empty() {
            sqlx::query("UPDATE albums SET name = ? WHERE id = ?")
                .bind(trimmed)
                .bind(id)
                .execute(&mut *tx)
                .await?;
            album.name = trimmed.to_string();
        }
    }

    // double option: Some(None) = explicit JSON null -> clear the column.
    if let Some(ref description) = payload.description {
        match description {
            Some(value) => {
                sqlx::query("UPDATE albums SET description = ? WHERE id = ?")
                    .bind(value)
                    .bind(id)
                    .execute(&mut *tx)
                    .await?;
                album.description = Some(value.clone());
            }
            None => {
                sqlx::query("UPDATE albums SET description = NULL WHERE id = ?")
                    .bind(id)
                    .execute(&mut *tx)
                    .await?;
                album.description = None;
            }
        }
    }

    if let Some(ref cover_video_id) = payload.cover_video_id {
        match cover_video_id {
            Some(vid) => {
                sqlx::query("UPDATE albums SET cover_video_id = ? WHERE id = ?")
                    .bind(vid)
                    .bind(id)
                    .execute(&mut *tx)
                    .await?;
                album.cover_video_id = Some(vid.clone());
            }
            None => {
                sqlx::query("UPDATE albums SET cover_video_id = NULL WHERE id = ?")
                    .bind(id)
                    .execute(&mut *tx)
                    .await?;
                album.cover_video_id = None;
            }
        }
    }

    tx.commit().await?;
    Ok(Some(album))
}

pub async fn delete_album(pool: &SqlitePool, id: &str) -> Result<bool, sqlx::Error> {
    // Videos are never touched; only membership rows and the album itself are removed
    let mut tx = pool.begin().await?;

    sqlx::query("DELETE FROM album_videos WHERE album_id = ?")
        .bind(id)
        .execute(&mut *tx)
        .await?;

    let res = sqlx::query("DELETE FROM albums WHERE id = ?")
        .bind(id)
        .execute(&mut *tx)
        .await?;

    tx.commit().await?;

    Ok(res.rows_affected() > 0)
}

pub async fn add_videos_to_album(
    pool: &SqlitePool,
    album_id: &str,
    video_ids: &[String],
) -> Result<u64, sqlx::Error> {
    if video_ids.is_empty() {
        return Ok(0);
    }

    let mut tx = pool.begin().await?;
    let mut added: u64 = 0;

    for chunk in video_ids.chunks(MAX_IDS_PER_QUERY) {
        let placeholders = vec!["?"; chunk.len()].join(", ");
        let query = format!(
            "INSERT OR IGNORE INTO album_videos (album_id, video_id)
             SELECT ?, id FROM videos WHERE id IN ({})",
            placeholders
        );

        let mut q = sqlx::query(&query).bind(album_id);
        for vid in chunk {
            q = q.bind(vid);
        }

        added += q.execute(&mut *tx).await?.rows_affected();
    }

    tx.commit().await?;
    Ok(added)
}

pub async fn remove_videos_from_album(
    pool: &SqlitePool,
    album_id: &str,
    video_ids: &[String],
) -> Result<u64, sqlx::Error> {
    if video_ids.is_empty() {
        return Ok(0);
    }

    let mut tx = pool.begin().await?;
    let mut removed: u64 = 0;

    for chunk in video_ids.chunks(MAX_IDS_PER_QUERY) {
        let placeholders = vec!["?"; chunk.len()].join(", ");
        let query = format!(
            "DELETE FROM album_videos WHERE album_id = ? AND video_id IN ({})",
            placeholders
        );

        let mut q = sqlx::query(&query).bind(album_id);
        for vid in chunk {
            q = q.bind(vid);
        }

        removed += q.execute(&mut *tx).await?.rows_affected();
    }

    tx.commit().await?;
    Ok(removed)
}

pub async fn list_album_videos(
    pool: &SqlitePool,
    album_id: &str,
) -> Result<Vec<Video>, sqlx::Error> {
    sqlx::query_as::<_, Video>(
        "SELECT v.* FROM videos v
         INNER JOIN album_videos av ON av.video_id = v.id
         WHERE av.album_id = ?
         ORDER BY av.added_at DESC",
    )
    .bind(album_id)
    .fetch_all(pool)
    .await
}

/// Paginated album membership: returns `(items, total)`.
pub async fn list_album_videos_page(
    pool: &SqlitePool,
    album_id: &str,
    limit: i64,
    offset: i64,
) -> Result<(Vec<Video>, i64), sqlx::Error> {
    let limit = limit.clamp(1, MAX_PAGE_LIMIT);
    let offset = offset.max(0);

    let total: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM album_videos WHERE album_id = ?")
        .bind(album_id)
        .fetch_one(pool)
        .await?;

    let items = sqlx::query_as::<_, Video>(
        "SELECT v.* FROM videos v
         INNER JOIN album_videos av ON av.video_id = v.id
         WHERE av.album_id = ?
         ORDER BY av.added_at DESC LIMIT ? OFFSET ?",
    )
    .bind(album_id)
    .bind(limit)
    .bind(offset)
    .fetch_all(pool)
    .await?;

    Ok((items, total))
}

pub async fn list_album_video_ids(
    pool: &SqlitePool,
    album_id: &str,
) -> Result<Vec<String>, sqlx::Error> {
    let rows: Vec<(String,)> = sqlx::query_as(
        "SELECT video_id FROM album_videos WHERE album_id = ? ORDER BY added_at ASC",
    )
    .bind(album_id)
    .fetch_all(pool)
    .await?;

    Ok(rows.into_iter().map(|r| r.0).collect())
}

pub async fn set_cover_video(
    pool: &SqlitePool,
    album_id: &str,
    video_id: Option<&str>,
) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE albums SET cover_video_id = ? WHERE id = ?")
        .bind(video_id)
        .bind(album_id)
        .execute(pool)
        .await?;
    Ok(())
}

/// Stores the cover location. Callers pass a path RELATIVE to storage
/// (`covers/<id>.<ext>`) so the database survives a storage root move.
pub async fn set_cover_image(
    pool: &SqlitePool,
    album_id: &str,
    path: Option<&str>,
) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE albums SET cover_image = ? WHERE id = ?")
        .bind(path)
        .bind(album_id)
        .execute(pool)
        .await?;
    Ok(())
}
