use crate::{
    auth::AuthUser,
    db::{
        albums,
        models::{AlbumMembersPayload, CreateAlbumPayload, Page, UpdateAlbumPayload},
        videos::{clamp_limit, clamp_offset},
    },
    error::ApiError,
    routes::stream::serve_static_file,
    state::AppState,
};
use axum::{
    extract::{Multipart, Path, Query, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    Extension, Json,
};
use serde::Deserialize;
use std::path::Path as StdPath;
use tokio::io::AsyncWriteExt;
use uuid::Uuid;

const COVER_EXTENSIONS: [&str; 4] = ["jpg", "jpeg", "png", "webp"];
/// Hard cap for an uploaded cover image.
const MAX_COVER_BYTES: usize = 5 * 1024 * 1024;

/// Relative cover location stored in `albums.cover_image`.
fn cover_rel_path(album_id: &str, ext: &str) -> String {
    format!("covers/{}.{}", album_id, ext)
}

/// Absolute on-disk location for a relative cover path.
fn cover_abs_path(state: &AppState, rel: &str) -> String {
    format!("{}/{}", state.config.storage_path, rel)
}

fn cover_content_type(path: &str) -> &'static str {
    let ext = StdPath::new(path)
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_lowercase());
    match ext.as_deref() {
        Some("png") => "image/png",
        Some("webp") => "image/webp",
        _ => "image/jpeg",
    }
}

/// Extension from real magic bytes — the only trustworthy signal.
fn cover_ext_from_magic(bytes: &[u8]) -> Option<&'static str> {
    if bytes.len() >= 3 && bytes[0] == 0xFF && bytes[1] == 0xD8 && bytes[2] == 0xFF {
        Some("jpg")
    } else if bytes.len() >= 4
        && bytes[0] == 0x89
        && bytes[1] == 0x50
        && bytes[2] == 0x4E
        && bytes[3] == 0x47
    {
        Some("png")
    } else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some("webp")
    } else {
        None
    }
}

/// Resolve a stored cover path. New rows hold a path relative to the storage
/// root (`covers/<id>.<ext>`); legacy rows hold an absolute path — accept both.
fn resolve_cover_path(storage_path: &str, stored: &str) -> Result<String, ApiError> {
    if StdPath::new(stored).is_absolute() {
        return Ok(stored.to_string());
    }
    if stored.contains('\0') || stored.split('/').any(|seg| seg == "..") {
        return Err(ApiError::bad_request(
            "invalid_cover_path",
            "Invalid cover path",
        ));
    }
    Ok(format!("{}/{}", storage_path, stored))
}

#[derive(Deserialize)]
pub struct AlbumVideosQuery {
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

pub async fn list_albums(State(state): State<AppState>) -> Result<impl IntoResponse, ApiError> {
    let list = albums::list_albums(&state.pool).await.map_err(|e| {
        tracing::error!("Album list failed: {}", e);
        ApiError::internal()
    })?;
    Ok(Json(list))
}

pub async fn create_album(
    State(state): State<AppState>,
    Extension(user): Extension<AuthUser>,
    Json(payload): Json<CreateAlbumPayload>,
) -> Result<impl IntoResponse, ApiError> {
    let album_id = Uuid::new_v4().to_string();
    let album = albums::create_album(&state.pool, &album_id, &payload)
        .await
        .map_err(|e| {
            tracing::error!("Album create failed: {} ({})", payload.name, e);
            ApiError::internal()
        })?;

    tracing::info!(
        "Album created: {} '{}' by {}",
        album.id,
        album.name,
        user.username
    );
    Ok((StatusCode::CREATED, Json(album)))
}

pub async fn get_album(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<impl IntoResponse, ApiError> {
    let album = albums::get_album(&state.pool, &id).await.map_err(|e| {
        tracing::error!("Album lookup failed: {} ({})", id, e);
        ApiError::internal()
    })?;

    match album {
        Some(a) => Ok(Json(a)),
        None => Err(ApiError::not_found("Album not found")),
    }
}

pub async fn update_album(
    State(state): State<AppState>,
    Extension(user): Extension<AuthUser>,
    Path(id): Path<String>,
    Json(payload): Json<UpdateAlbumPayload>,
) -> Result<impl IntoResponse, ApiError> {
    // vidme-audit-log (06-12-26): nilai lama untuk log transisi.
    let before = albums::get_album(&state.pool, &id).await.ok().flatten();

    let updated = albums::update_album(&state.pool, &id, &payload)
        .await
        .map_err(|e| {
            tracing::error!("Album update failed: {} ({})", id, e);
            ApiError::internal()
        })?;

    match updated {
        Some(a) => {
            match &before {
                Some(b) if b.name != a.name => {
                    tracing::info!(
                        "Album updated: {} name '{}' -> '{}' by {}",
                        a.id,
                        b.name,
                        a.name,
                        user.username
                    )
                }
                Some(b) if b.description != a.description => {
                    tracing::info!("Album updated: {} description changed", a.id)
                }
                Some(b) if b.cover_video_id != a.cover_video_id => {
                    tracing::info!(
                        "Album updated: {} cover_video {:?} -> {:?}",
                        a.id,
                        b.cover_video_id,
                        a.cover_video_id
                    )
                }
                _ => tracing::info!("Album updated: {} '{}' (no effective change)", a.id, a.name),
            }
            Ok(Json(a))
        }
        None => {
            tracing::warn!("Album update: not found ({})", id);
            Err(ApiError::not_found("Album not found"))
        }
    }
}

pub async fn delete_album(
    State(state): State<AppState>,
    Extension(user): Extension<AuthUser>,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiError> {
    // vidme-audit-log (06-12-26): nama sebelum terhapus untuk log.
    let before = albums::get_album(&state.pool, &id).await.ok().flatten();

    let deleted = albums::delete_album(&state.pool, &id).await.map_err(|e| {
        tracing::error!("Album delete failed: {} ({})", id, e);
        ApiError::internal()
    })?;

    if !deleted {
        tracing::warn!("Album delete: not found ({})", id);
        return Err(ApiError::not_found("Album not found"));
    }
    tracing::info!(
        "Album deleted: {} '{}' (videos untouched) by {}",
        id,
        before.as_ref().map(|b| b.name.as_str()).unwrap_or("?"),
        user.username
    );

    // Album is gone; clean up its own cover files (videos are never touched)
    for ext in COVER_EXTENSIONS {
        let rel = cover_rel_path(&id, ext);
        let _ = tokio::fs::remove_file(cover_abs_path(&state, &rel)).await;
    }
    // Legacy rows stored an absolute path; remove that one too.
    if let Some(legacy) = before.and_then(|b| b.cover_image) {
        if StdPath::new(&legacy).is_absolute() {
            let _ = tokio::fs::remove_file(&legacy).await;
        }
    }

    Ok(StatusCode::NO_CONTENT)
}

pub async fn add_videos_to_album(
    State(state): State<AppState>,
    Extension(_user): Extension<AuthUser>,
    Path(id): Path<String>,
    Json(payload): Json<AlbumMembersPayload>,
) -> Result<impl IntoResponse, ApiError> {
    let existing = albums::get_album(&state.pool, &id).await.map_err(|e| {
        tracing::error!("Album lookup failed: {} ({})", id, e);
        ApiError::internal()
    })?;
    let Some(album) = existing else {
        tracing::warn!("Album add members: not found ({})", id);
        return Err(ApiError::not_found("Album not found"));
    };

    let added = albums::add_videos_to_album(&state.pool, &id, &payload.video_ids)
        .await
        .map_err(|e| {
            tracing::error!("Album add members failed: {} ({})", id, e);
            ApiError::internal()
        })?;

    tracing::info!(
        "Album members added: {} '{}' requested={} added={}",
        id,
        album.name,
        payload.video_ids.len(),
        added
    );
    Ok(Json(serde_json::json!({ "success": true, "added": added })))
}

pub async fn remove_videos_from_album(
    State(state): State<AppState>,
    Extension(_user): Extension<AuthUser>,
    Path(id): Path<String>,
    Json(payload): Json<AlbumMembersPayload>,
) -> Result<impl IntoResponse, ApiError> {
    let existing = albums::get_album(&state.pool, &id).await.map_err(|e| {
        tracing::error!("Album lookup failed: {} ({})", id, e);
        ApiError::internal()
    })?;
    let Some(album) = existing else {
        tracing::warn!("Album remove members: not found ({})", id);
        return Err(ApiError::not_found("Album not found"));
    };

    let removed = albums::remove_videos_from_album(&state.pool, &id, &payload.video_ids)
        .await
        .map_err(|e| {
            tracing::error!("Album remove members failed: {} ({})", id, e);
            ApiError::internal()
        })?;

    tracing::info!(
        "Album members removed: {} '{}' requested={} removed={}",
        id,
        album.name,
        payload.video_ids.len(),
        removed
    );
    Ok(Json(
        serde_json::json!({ "success": true, "removed": removed }),
    ))
}

pub async fn list_album_videos(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(query): Query<AlbumVideosQuery>,
) -> Result<impl IntoResponse, ApiError> {
    let existing = albums::get_album(&state.pool, &id).await.map_err(|e| {
        tracing::error!("Album lookup failed: {} ({})", id, e);
        ApiError::internal()
    })?;
    if existing.is_none() {
        return Err(ApiError::not_found("Album not found"));
    }

    let limit = clamp_limit(query.limit);
    let offset = clamp_offset(query.offset);

    let (items, total) = albums::list_album_videos_page(&state.pool, &id, limit, offset)
        .await
        .map_err(|e| {
            tracing::error!("Album videos list failed: {} ({})", id, e);
            ApiError::internal()
        })?;

    Ok(Json(Page {
        items,
        total,
        limit,
        offset,
    }))
}

pub async fn set_album_cover(
    State(state): State<AppState>,
    Extension(_user): Extension<AuthUser>,
    Path(id): Path<String>,
    mut multipart: Multipart,
) -> Result<impl IntoResponse, ApiError> {
    let existing = albums::get_album(&state.pool, &id).await.map_err(|e| {
        tracing::error!("Album lookup failed: {} ({})", id, e);
        ApiError::internal()
    })?;
    if existing.is_none() {
        return Err(ApiError::not_found("Album not found"));
    }

    while let Some(mut field) = multipart
        .next_field()
        .await
        .map_err(|e| ApiError::bad_request("bad_multipart", e.to_string()))?
    {
        if field.name() != Some("file") {
            continue;
        }

        // Stream the upload with a hard cap instead of buffering it whole.
        let mut data: Vec<u8> = Vec::new();
        while let Some(chunk) = field
            .chunk()
            .await
            .map_err(|e| ApiError::bad_request("bad_multipart", e.to_string()))?
        {
            if data.len() + chunk.len() > MAX_COVER_BYTES {
                return Err(ApiError::payload_too_large(
                    "Cover image must be 5 MB or smaller",
                ));
            }
            data.extend_from_slice(&chunk);
        }

        let ext = cover_ext_from_magic(&data).ok_or_else(|| {
            ApiError::bad_request(
                "invalid_cover_image",
                "Only JPEG, PNG, or WEBP images are allowed",
            )
        })?;

        let covers_dir = format!("{}/covers", state.config.storage_path);
        tokio::fs::create_dir_all(&covers_dir)
            .await
            .map_err(ApiError::from)?;

        let rel = cover_rel_path(&id, ext);
        let target = cover_abs_path(&state, &rel);
        let tmp = format!("{}.tmp", target);

        let mut file = tokio::fs::File::create(&tmp)
            .await
            .map_err(ApiError::from)?;
        file.write_all(&data).await.map_err(ApiError::from)?;
        file.flush().await.map_err(ApiError::from)?;
        file.sync_all().await.map_err(ApiError::from)?;
        drop(file);

        // Swap in the new cover BEFORE removing the old files: a failure here
        // leaves the previous cover intact instead of no cover at all.
        tokio::fs::rename(&tmp, &target).await.map_err(|e| {
            tracing::error!("Album cover rename failed: {} ({})", id, e);
            ApiError::internal()
        })?;

        // Remove stale covers with a different extension.
        for old_ext in COVER_EXTENSIONS {
            if old_ext != ext {
                let old_rel = cover_rel_path(&id, old_ext);
                let _ = tokio::fs::remove_file(cover_abs_path(&state, &old_rel)).await;
            }
        }

        albums::set_cover_image(&state.pool, &id, Some(rel.as_str()))
            .await
            .map_err(|e| {
                tracing::error!("Album cover set failed: {} ({})", id, e);
                ApiError::internal()
            })?;

        tracing::info!("Album cover set: {} ext={} bytes={}", id, ext, data.len());

        let album = albums::get_album(&state.pool, &id).await.map_err(|e| {
            tracing::error!("Album lookup failed: {} ({})", id, e);
            ApiError::internal()
        })?;
        return match album {
            Some(a) => Ok(Json(a)),
            None => Err(ApiError::not_found("Album not found")),
        };
    }

    Err(ApiError::bad_request(
        "missing_file",
        "Missing 'file' field",
    ))
}

pub async fn get_cover_image(
    State(state): State<AppState>,
    Path(album_id): Path<String>,
) -> Result<Response, ApiError> {
    let album = albums::get_album(&state.pool, &album_id)
        .await
        .map_err(|e| {
            tracing::error!("Album lookup failed: {} ({})", album_id, e);
            ApiError::internal()
        })?;

    let cover = album
        .and_then(|a| a.cover_image)
        .ok_or_else(|| ApiError::not_found("Album cover not found"))?;

    let abs = resolve_cover_path(&state.config.storage_path, &cover)?;
    let content_type = cover_content_type(&abs);
    serve_static_file(StdPath::new(&abs), content_type)
        .await
        .map_err(|_| ApiError::not_found("Album cover not found"))
}
