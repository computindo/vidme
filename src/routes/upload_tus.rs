use crate::{
    auth::AuthUser,
    db,
    error::ApiError,
    media::{probe, worker::ProcessJob},
    state::AppState,
};
use axum::{
    body::{Body, Bytes},
    extract::{Path, State},
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    Extension,
};
use base64::Engine;
use sqlx::SqlitePool;
use std::collections::HashMap;
use std::sync::{Arc, Mutex as StdMutex, OnceLock};
use tokio::fs::{File, OpenOptions};
use tokio::io::AsyncWriteExt;
use tokio::sync::Mutex as AsyncMutex;
use uuid::Uuid;

const TUS_VERSION: &str = "1.0.0";
/// Abandoned uploads older than this are reaped (row + chunk file) by the GC task.
const TUS_ABANDON_HOURS: i64 = 48;

#[derive(Debug, Clone, sqlx::FromRow)]
struct TusUploadRow {
    id: String,
    user_id: Option<String>,
    upload_length: i64,
    offset: i64,
    title: Option<String>,
    folder_id: Option<String>,
}

fn parse_tus_metadata(header_val: &str) -> (String, Option<String>, String) {
    let mut filename = "upload.mp4".to_string();
    let mut title = "untitled".to_string();
    let mut folder_id = None;

    for part in header_val.split(',') {
        let mut kv = part.trim().splitn(2, ' ');
        if let (Some(k), Some(v_b64)) = (kv.next(), kv.next()) {
            if let Ok(decoded_bytes) =
                base64::engine::general_purpose::STANDARD.decode(v_b64.trim())
            {
                if let Ok(val) = String::from_utf8(decoded_bytes) {
                    match k {
                        "filename" | "name" => filename = val,
                        "title" => title = val,
                        "folderId" | "folder_id" => {
                            let t = val.trim();
                            if !t.is_empty() {
                                folder_id = Some(t.to_string());
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
    }

    if title == "untitled" && !filename.is_empty() {
        if let Some(stem) = std::path::Path::new(&filename)
            .file_stem()
            .and_then(|s| s.to_str())
        {
            title = stem.to_string();
        }
    }

    (filename, folder_id, title)
}

/// Every upload id in the URL must be a UUID — this is also the guard that keeps
/// a crafted id from escaping `tus-chunks/` through path joins.
fn parse_upload_id(id: &str) -> Result<String, ApiError> {
    Uuid::parse_str(id)
        .map(|parsed| parsed.to_string())
        .map_err(|_| ApiError::bad_request("invalid_upload_id", "Upload id must be a UUID"))
}

// vidme-tus-lock (17-12-26): satu mutex async per upload id. Dua PATCH bersamaan
// pada upload yang sama antre di sini; yang kedua membaca ulang offset dari DB
// lalu ditolak 409, bukan menulis byte tumpang tindih.
type UploadLocks = StdMutex<HashMap<String, Arc<AsyncMutex<()>>>>;

fn upload_locks() -> &'static UploadLocks {
    static LOCKS: OnceLock<UploadLocks> = OnceLock::new();
    LOCKS.get_or_init(|| StdMutex::new(HashMap::new()))
}

fn upload_lock(id: &str) -> Arc<AsyncMutex<()>> {
    let mut map = match upload_locks().lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    };
    // ponytail: entries are never pruned (one Arc per upload id, tiny); if the
    // map ever matters, drop entries with `Arc::strong_count == 1` in the GC task.
    map.entry(id.to_string())
        .or_insert_with(|| Arc::new(AsyncMutex::new(())))
        .clone()
}

async fn fetch_upload(pool: &SqlitePool, id: &str) -> Result<Option<TusUploadRow>, sqlx::Error> {
    sqlx::query_as::<_, TusUploadRow>(
        "SELECT id, user_id, upload_length, offset, title, folder_id
         FROM tus_uploads WHERE id = ?",
    )
    .bind(id)
    .fetch_optional(pool)
    .await
}

async fn delete_upload_row(pool: &SqlitePool, id: &str) {
    if let Err(e) = sqlx::query("DELETE FROM tus_uploads WHERE id = ?")
        .bind(id)
        .execute(pool)
        .await
    {
        tracing::warn!("TUS: failed to delete upload row {}: {}", id, e);
    }
}

fn body_ok(builder: axum::http::response::Builder) -> Response {
    // Static headers only, so this cannot realistically fail; stay non-panicking.
    builder
        .body(Body::empty())
        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}

// POST /api/upload/tus - Create upload
pub async fn create_upload(
    State(state): State<AppState>,
    Extension(user): Extension<AuthUser>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let upload_length = headers
        .get("upload-length")
        .and_then(|h| h.to_str().ok())
        .and_then(|s| s.parse::<u64>().ok())
        .ok_or_else(|| {
            ApiError::bad_request("missing_upload_length", "Missing Upload-Length header")
        })?;

    let upload_id = Uuid::new_v4().to_string();
    let chunk_dir = format!("{}/tus-chunks", state.config.storage_path);
    tokio::fs::create_dir_all(&chunk_dir)
        .await
        .map_err(ApiError::from)?;

    let (filename, folder_id, title) = if let Some(meta_header) = headers.get("upload-metadata") {
        if let Ok(meta_str) = meta_header.to_str() {
            parse_tus_metadata(meta_str)
        } else {
            ("upload.mp4".into(), None, "untitled".into())
        }
    } else {
        ("upload.mp4".into(), None, "untitled".into())
    };

    // vidme-tus-resume (05-12-26): POST idempotent. Upload dengan dup_key yang masih
    // in-flight dilanjutkan: balas 201 + Location upload LAMA + Upload-Offset server
    // (client langsung HEAD/PATCH dari offset itu). Dulu di sini 409 "currently
    // uploading" mengunci retry file sama s.d. 3600s (jalur gagal client tak pernah
    // DELETE) -> gejala "TUS nggak jalan sama sekali setelah gagal sekali".
    // State in-flight sekarang di tabel `tus_uploads` (bukan RAM) supaya resume
    // tetap jalan setelah restart.
    let dup_key = format!("{}::{}", title, upload_length).to_lowercase();
    if let Some(existing) = sqlx::query_as::<_, TusUploadRow>(
        "SELECT id, user_id, upload_length, offset, title, folder_id
         FROM tus_uploads WHERE dup_key = ? ORDER BY updated_at DESC LIMIT 1",
    )
    .bind(&dup_key)
    .fetch_optional(&state.pool)
    .await
    .map_err(ApiError::from)?
    {
        let existing_path = format!("{}/{}", chunk_dir, existing.id);
        if tokio::fs::try_exists(&existing_path).await.unwrap_or(false) {
            tracing::info!(
                "TUS create resumed (idempotent): '{}' -> {} @ offset {}",
                title,
                existing.id,
                existing.offset
            );
            return Ok(body_ok(
                Response::builder()
                    .status(StatusCode::CREATED)
                    .header("Tus-Resumable", TUS_VERSION)
                    .header(header::LOCATION, format!("/api/upload/tus/{}", existing.id))
                    .header("Upload-Length", existing.upload_length.to_string())
                    .header("Upload-Offset", existing.offset.to_string())
                    .header(
                        header::ACCESS_CONTROL_EXPOSE_HEADERS,
                        "Location, Tus-Resumable, Upload-Offset, Upload-Length",
                    ),
            ));
        }
        // Chunk lama hilang dari disk -> kunci basi, bersihkan lalu buat baru.
        delete_upload_row(&state.pool, &existing.id).await;
    }

    // vidme-anti-duplicate: cek DB jika video sudah selesai/sedang transcode (< 10 menit)
    if let Ok(Some(_)) = db::videos::find_recent_duplicate(&state.pool, &title).await {
        tracing::warn!("TUS duplicate recent upload rejected: '{}'", title);
        return Err(ApiError::conflict(
            "duplicate_upload",
            "Conflict: Video already uploaded or currently processing",
        ));
    }

    let chunk_path = format!("{}/{}", chunk_dir, upload_id);
    File::create(&chunk_path).await.map_err(ApiError::from)?;

    sqlx::query(
        "INSERT INTO tus_uploads (id, user_id, upload_length, offset, title, folder_id, dup_key)
         VALUES (?, ?, ?, 0, ?, ?, ?)",
    )
    .bind(&upload_id)
    .bind(&user.id)
    .bind(upload_length as i64)
    .bind(&title)
    .bind(&folder_id)
    .bind(&dup_key)
    .execute(&state.pool)
    .await
    .map_err(ApiError::from)?;

    // vidme-audit-log (06-12-26): sesi baru tercipta (jalur resume sudah dilog di atas).
    tracing::info!(
        "TUS create: {} '{}' length={} folder={:?} user={} (source filename {})",
        upload_id,
        title,
        upload_length,
        folder_id,
        user.username,
        filename
    );

    Ok(body_ok(
        Response::builder()
            .status(StatusCode::CREATED)
            .header("Tus-Resumable", TUS_VERSION)
            .header(header::LOCATION, format!("/api/upload/tus/{}", upload_id))
            .header("Upload-Length", upload_length.to_string())
            .header(
                header::ACCESS_CONTROL_EXPOSE_HEADERS,
                "Location, Tus-Resumable, Upload-Offset, Upload-Length",
            ),
    ))
}

// HEAD /api/upload/tus/:id - Get upload offset for auto-resume
pub async fn get_upload_offset(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Response, ApiError> {
    let id = parse_upload_id(&id)?;
    let row = fetch_upload(&state.pool, &id)
        .await
        .map_err(ApiError::from)?
        .ok_or_else(|| ApiError::not_found("Upload not found"))?;

    Ok(body_ok(
        Response::builder()
            .status(StatusCode::OK)
            .header("Tus-Resumable", TUS_VERSION)
            .header("Upload-Offset", row.offset.to_string())
            .header("Upload-Length", row.upload_length.to_string())
            .header(header::CACHE_CONTROL, "no-store")
            .header(
                header::ACCESS_CONTROL_EXPOSE_HEADERS,
                "Upload-Offset, Upload-Length, Tus-Resumable",
            ),
    ))
}

// PATCH /api/upload/tus/:id - Append binary chunk
pub async fn upload_chunk(
    State(state): State<AppState>,
    Path(id): Path<String>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, ApiError> {
    let id = parse_upload_id(&id)?;
    let client_offset = headers
        .get("upload-offset")
        .and_then(|h| h.to_str().ok())
        .and_then(|s| s.parse::<u64>().ok())
        .ok_or_else(|| {
            ApiError::bad_request("missing_upload_offset", "Missing Upload-Offset header")
        })?;

    // Serialize concurrent PATCH on the same upload; the waiter re-reads the
    // offset below and fails with 409 instead of appending on top of a move.
    let lock = upload_lock(&id);
    let _guard = lock.lock().await;

    let chunk_dir = format!("{}/tus-chunks", state.config.storage_path);
    let chunk_path = format!("{}/{}", chunk_dir, id);

    let row = fetch_upload(&state.pool, &id)
        .await
        .map_err(ApiError::from)?
        .ok_or_else(|| ApiError::not_found("Upload not found"))?;

    let on_disk = tokio::fs::metadata(&chunk_path)
        .await
        .map_err(|_| ApiError::not_found("Upload not found"))?
        .len();
    if on_disk != row.offset as u64 {
        tracing::warn!(
            "TUS chunk state drift: {} db_offset={} disk={}",
            id,
            row.offset,
            on_disk
        );
        return Err(ApiError::conflict(
            "upload_state_mismatch",
            "Upload state out of sync; restart the upload",
        ));
    }

    if client_offset != row.offset as u64 {
        tracing::warn!(
            "TUS chunk offset mismatch: {} client={} server={}",
            id,
            client_offset,
            row.offset
        );
        return Err(ApiError::conflict(
            "offset_mismatch",
            format!(
                "Upload-Offset mismatch (client={}, server={})",
                client_offset, row.offset
            ),
        ));
    }

    let mut file = OpenOptions::new()
        .append(true)
        .open(&chunk_path)
        .await
        .map_err(ApiError::from)?;

    file.write_all(&body).await.map_err(ApiError::from)?;
    file.flush().await.map_err(ApiError::from)?;
    drop(file);

    let new_offset = client_offset + body.len() as u64;

    sqlx::query("UPDATE tus_uploads SET offset = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
        .bind(new_offset as i64)
        .bind(&id)
        .execute(&state.pool)
        .await
        .map_err(ApiError::from)?;

    // vidme-tus-log-demote (15-12-26): dulu info! per chunk = noise tiap PATCH.
    // Turun ke debug! — EnvFilter default vidme_backend=info tidak menampilkannya
    // (bisa dinyalakan via RUST_LOG bila debug TUS dibutuhkan lagi).
    tracing::debug!(
        "TUS chunk: {} offset {} -> {}",
        id,
        client_offset,
        new_offset
    );

    // Cek apakah upload sudah lengkap
    if new_offset as i64 >= row.upload_length {
        let title = row
            .title
            .clone()
            .filter(|t| !t.is_empty())
            .unwrap_or_else(|| "untitled".to_string());
        tracing::info!("TUS upload complete for: {} ({} bytes)", title, new_offset);

        // Validasi Codec Gate H.264
        match probe::probe_video(&chunk_path).await {
            Ok(probe_meta) => {
                let codec = probe_meta.codec.as_deref().unwrap_or("unknown");
                if !probe::is_codec_allowed(codec) {
                    tracing::warn!("TUS upload rejected: non-H.264 codec ({})", codec);
                    let _ = tokio::fs::remove_file(&chunk_path).await;
                    delete_upload_row(&state.pool, &id).await;
                    return Err(ApiError::new(
                        StatusCode::UNPROCESSABLE_ENTITY,
                        "unsupported_codec",
                        format!(
                            "Only H.264 video is accepted (got: {}). Convert first, then re-upload.",
                            codec
                        ),
                    ));
                }
            }
            Err(e) => {
                tracing::warn!("TUS upload probe failed: not a valid video ({})", e);
                let _ = tokio::fs::remove_file(&chunk_path).await;
                delete_upload_row(&state.pool, &id).await;
                return Err(ApiError::new(
                    StatusCode::UNPROCESSABLE_ENTITY,
                    "invalid_video",
                    "Uploaded file is not a valid video",
                ));
            }
        }

        // Pindahkan chunk ke staging. Upload id == video id.
        let staging_dir = format!("{}/staging", state.config.storage_path);
        let _ = tokio::fs::create_dir_all(&staging_dir).await;
        let staging_path = format!("{}/{}.mp4", staging_dir, id);

        let _ = tokio::fs::rename(&chunk_path, &staging_path).await;

        // Insert DB (owner ikut dicatat supaya aturan role bisa dicek)
        let dest_filename = format!("{}.mp4", id);
        if let Err(e) = db::videos::insert_video_with_owner(
            &state.pool,
            &id,
            &title,
            &dest_filename,
            row.folder_id.as_deref(),
            new_offset as i64,
            row.user_id.as_deref(),
        )
        .await
        {
            tracing::error!("Failed to insert video into DB: {}", e);
        } else {
            // Broadcast SSE event
            if let Ok(Some(video)) = db::videos::get_video(&state.pool, &id).await {
                let sse_msg = serde_json::json!({
                    "type": "video",
                    "video": video
                });
                let _ = state.sse_tx.send(sse_msg.to_string());
            }

            // Dispatch ke media worker
            let _ = state
                .worker_tx
                .send(ProcessJob {
                    video_id: id.clone(),
                    staging_path,
                })
                .await;
        }

        delete_upload_row(&state.pool, &id).await;
    }

    Ok(body_ok(
        Response::builder()
            .status(StatusCode::NO_CONTENT)
            .header("Tus-Resumable", TUS_VERSION)
            .header("Upload-Offset", new_offset.to_string())
            .header(
                header::ACCESS_CONTROL_EXPOSE_HEADERS,
                "Upload-Offset, Tus-Resumable",
            ),
    ))
}

// DELETE /api/upload/tus/:id - Terminate upload
pub async fn terminate_upload(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Response, ApiError> {
    let id = parse_upload_id(&id)?;
    let chunk_dir = format!("{}/tus-chunks", state.config.storage_path);
    let chunk_path = format!("{}/{}", chunk_dir, id);

    // vidme-audit-log (06-12-26): terminate tercatat.
    match fetch_upload(&state.pool, &id)
        .await
        .map_err(ApiError::from)?
    {
        Some(row) => {
            tracing::info!(
                "TUS terminate: {} '{}' last_offset={}",
                id,
                row.title.as_deref().unwrap_or("?"),
                row.offset
            );
        }
        None => {
            tracing::info!("TUS terminate: {} (unknown upload)", id);
        }
    }

    let _ = tokio::fs::remove_file(&chunk_path).await;
    let _ = tokio::fs::remove_file(format!("{}/{}.meta", chunk_dir, id)).await;
    delete_upload_row(&state.pool, &id).await;

    Ok(body_ok(
        Response::builder()
            .status(StatusCode::NO_CONTENT)
            .header("Tus-Resumable", TUS_VERSION),
    ))
}

// Background GC to clean up abandoned chunks/rows (>48 hours)
pub fn spawn_tus_gc(storage_path: String) {
    tokio::spawn(async move {
        let chunk_dir = format!("{}/tus-chunks", storage_path);
        let db_path = format!("{}/vidme.sqlite", storage_path);
        let max_age = std::time::Duration::from_secs(TUS_ABANDON_HOURS as u64 * 3600);
        // GC lives outside AppState, so it keeps its own handle to the same
        // SQLite file (WAL, busy_timeout) opened lazily on the first sweep.
        let mut pool: Option<SqlitePool> = None;

        loop {
            tokio::time::sleep(tokio::time::Duration::from_secs(30 * 60)).await;

            if pool.is_none() {
                match db::init_pool(&db_path).await {
                    Ok(p) => pool = Some(p),
                    Err(e) => tracing::warn!("TUS GC: cannot open database {}: {}", db_path, e),
                }
            }

            // 1) Rows untouched for 48h -> delete chunk file + row.
            if let Some(p) = pool.as_ref() {
                let stale_query = format!(
                    "SELECT id FROM tus_uploads WHERE updated_at <= datetime('now', '-{} hours')",
                    TUS_ABANDON_HOURS
                );
                match sqlx::query_as::<_, (String,)>(&stale_query)
                    .fetch_all(p)
                    .await
                {
                    Ok(rows) => {
                        for (id,) in rows {
                            let _ = tokio::fs::remove_file(format!("{}/{}", chunk_dir, id)).await;
                            match sqlx::query("DELETE FROM tus_uploads WHERE id = ?")
                                .bind(&id)
                                .execute(p)
                                .await
                            {
                                Ok(_) => tracing::info!("TUS GC: reaped abandoned upload {}", id),
                                Err(e) => {
                                    tracing::warn!("TUS GC: row delete failed for {}: {}", id, e)
                                }
                            }
                        }
                    }
                    Err(e) => tracing::warn!("TUS GC: stale row sweep failed: {}", e),
                }
            }

            // 2) Chunk files older than 48h with no DB row (crash between file
            //    create and insert, or the row was reaped above).
            if let Ok(mut entries) = tokio::fs::read_dir(&chunk_dir).await {
                while let Ok(Some(entry)) = entries.next_entry().await {
                    let meta = match entry.metadata().await {
                        Ok(m) => m,
                        Err(_) => continue,
                    };
                    let modified = match meta.modified() {
                        Ok(m) => m,
                        Err(_) => continue,
                    };
                    let age = match modified.elapsed() {
                        Ok(a) => a,
                        Err(_) => continue,
                    };
                    if age <= max_age {
                        continue;
                    }
                    let name = entry.file_name().to_string_lossy().to_string();
                    let still_live = match pool.as_ref() {
                        Some(p) => {
                            let exists = sqlx::query_scalar::<_, i64>(
                                "SELECT COUNT(*) FROM tus_uploads WHERE id = ?",
                            )
                            .bind(&name)
                            .fetch_one(p)
                            .await;
                            match exists {
                                Ok(count) => count > 0,
                                // On a query error assume the upload is alive.
                                Err(_) => true,
                            }
                        }
                        None => true,
                    };
                    if still_live {
                        continue;
                    }
                    tracing::info!("Cleaning up expired TUS chunk: {:?}", entry.path());
                    let _ = tokio::fs::remove_file(entry.path()).await;
                }
            }
        }
    });
}
