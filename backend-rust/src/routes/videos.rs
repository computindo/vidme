use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    response::IntoResponse,
    Json,
};
use serde::Deserialize;
use crate::{
    db::{
        models::{PinVideoPayload, UpdateVideoPayload},
        videos,
    },
    state::AppState,
};

#[derive(Deserialize)]
pub struct VideoListQuery {
    pub folder_id: Option<String>,
}

pub async fn list_videos(
    State(state): State<AppState>,
    Query(query): Query<VideoListQuery>,
) -> Result<impl IntoResponse, (StatusCode, String)> {
    let list = videos::list_videos(&state.pool, query.folder_id.as_deref())
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    Ok(Json(list))
}

pub async fn get_video(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<impl IntoResponse, (StatusCode, String)> {
    let video = videos::get_video(&state.pool, &id)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    match video {
        Some(v) => Ok(Json(v)),
        None => Err((StatusCode::NOT_FOUND, "Video not found".to_string())),
    }
}

pub async fn update_video(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(payload): Json<UpdateVideoPayload>,
) -> Result<impl IntoResponse, (StatusCode, String)> {
    // vidme-audit-log (06-12-26): ambil nilai lama untuk log transisi.
    let before = videos::get_video(&state.pool, &id).await.ok().flatten();

    let updated = videos::update_video_details(&state.pool, &id, &payload)
        .await
        .map_err(|e| {
            tracing::error!("Video update failed: {} ({})", id, e);
            (StatusCode::INTERNAL_SERVER_ERROR, e.to_string())
        })?;

    match updated {
        Some(v) => {
            let mut changes: Vec<String> = Vec::new();
            if let Some(ref b) = before {
                if v.title != b.title {
                    changes.push(format!("title '{}' -> '{}'", b.title, v.title));
                }
                if v.folder_id != b.folder_id {
                    changes.push(format!(
                        "folder {:?} -> {:?}",
                        b.folder_id, v.folder_id
                    ));
                }
                if v.tags != b.tags {
                    changes.push(format!("tags {:?} -> {:?}", b.tags, v.tags));
                }
            }
            if changes.is_empty() {
                tracing::info!("Video updated: {} '{}' (no effective change)", v.id, v.title);
            } else {
                tracing::info!("Video updated: {} '{}' [{}]", v.id, v.title, changes.join(", "));
            }
            let sse_msg = serde_json::json!({
                "type": "video",
                "video": v
            });
            let _ = state.sse_tx.send(sse_msg.to_string());
            Ok(Json(v))
        }
        None => {
            tracing::warn!("Video update: not found ({})", id);
            Err((StatusCode::NOT_FOUND, "Video not found".to_string()))
        }
    }
}

pub async fn pin_video(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(payload): Json<PinVideoPayload>,
) -> Result<impl IntoResponse, (StatusCode, String)> {
    let updated = videos::toggle_pin_video(&state.pool, &id, payload.is_pinned)
        .await
        .map_err(|e| {
            tracing::error!("Video pin failed: {} ({})", id, e);
            (StatusCode::INTERNAL_SERVER_ERROR, e.to_string())
        })?;

    match updated {
        Some(v) => {
            tracing::info!("Video pinned={}: {} '{}'", v.is_pinned, v.id, v.title);
            let sse_msg = serde_json::json!({
                "type": "video",
                "video": v
            });
            let _ = state.sse_tx.send(sse_msg.to_string());
            Ok(Json(v))
        }
        None => {
            tracing::warn!("Video pin: not found ({})", id);
            Err((StatusCode::NOT_FOUND, "Video not found".to_string()))
        }
    }
}

pub async fn delete_video(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<impl IntoResponse, (StatusCode, String)> {
    let video = videos::get_video(&state.pool, &id)
        .await
        .map_err(|e| {
            tracing::error!("Video delete lookup failed: {} ({})", id, e);
            (StatusCode::INTERNAL_SERVER_ERROR, e.to_string())
        })?;

    let Some(v) = video else {
        tracing::warn!("Video delete: not found ({})", id);
        return Err((StatusCode::NOT_FOUND, "Video not found".to_string()));
    };

    let deleted = videos::delete_video(&state.pool, &id)
        .await
        .map_err(|e| {
            tracing::error!("Video delete failed: {} ({})", id, e);
            (StatusCode::INTERNAL_SERVER_ERROR, e.to_string())
        })?;

    if !deleted {
        tracing::warn!("Video delete: row already gone ({})", id);
        return Err((StatusCode::NOT_FOUND, "Video not found".to_string()));
    }
    tracing::info!("Video deleted: {} '{}' (filename={}, folder={:?}, {} bytes)", v.id, v.title, v.filename, v.folder_id, v.size_bytes.unwrap_or(0));

    let storage = &state.config.storage_path;
    let transcoded = format!("{}/transcoded/{}.mp4", storage, id);
    let thumb = format!("{}/thumbnails/{}.jpg", storage, id);
    let storyboard = format!("{}/thumbnails/{}.storyboard.jpg", storage, id);
    let clip_webm = format!("{}/thumbnails/{}.clip.webm", storage, id);
    let clip_mp4 = format!("{}/thumbnails/{}.clip.mp4", storage, id);
    let staging = format!("{}/staging/{}.mp4", storage, id);
    let orig = format!("{}/original/{}", storage, v.filename);

    let _ = tokio::fs::remove_file(transcoded).await;
    let _ = tokio::fs::remove_file(thumb).await;
    let _ = tokio::fs::remove_file(storyboard).await;
    let _ = tokio::fs::remove_file(clip_webm).await;
    let _ = tokio::fs::remove_file(clip_mp4).await;
    let _ = tokio::fs::remove_file(staging).await;
    let _ = tokio::fs::remove_file(orig).await;

    let sse_msg = serde_json::json!({
        "type": "video:deleted",
        "id": id
    });
    let _ = state.sse_tx.send(sse_msg.to_string());
    let sse_msg_legacy = serde_json::json!({
        "type": "video-deleted",
        "id": id
    });
    let _ = state.sse_tx.send(sse_msg_legacy.to_string());

    state.suggestions.on_video_deleted(&id).await;

    Ok(Json(serde_json::json!({ "success": true })))
}

pub async fn get_suggestions(
    State(state): State<AppState>,
) -> Result<impl IntoResponse, (StatusCode, String)> {
    let list = state
        .suggestions
        .get_suggestions(&state.pool)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    Ok(Json(list))
}
