use crate::{
    auth::{AuthUser, Role},
    db::{
        models::{Page, PinVideoPayload, UpdateVideoPayload},
        videos,
    },
    error::ApiError,
    state::AppState,
};
use axum::{
    extract::{Path, Query, State},
    response::IntoResponse,
    Extension, Json,
};
use serde::Deserialize;

/// Hard cap for `?limit=` (also enforced in `db::videos::MAX_PAGE_LIMIT`).
const MAX_PAGE_LIMIT: i64 = 500;
const DEFAULT_PAGE_LIMIT: i64 = 50;

#[derive(Deserialize)]
pub struct VideoListQuery {
    pub folder_id: Option<String>,
    // vidme-v020-route: server-side search + filters, all combinable (AND).
    pub q: Option<String>,
    pub pinned: Option<String>,
    pub sort: Option<String>,
    pub tag: Option<String>,
    pub orientation: Option<String>,
    pub uncategorized: Option<String>,
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

/// Query flags arrive as `1`/`true`/`yes`/`on`; anything else means off.
fn flag(value: Option<&str>) -> bool {
    matches!(
        value.map(str::trim),
        Some("1") | Some("true") | Some("yes") | Some("on")
    )
}

/// Empty strings are treated as "filter absent".
fn non_empty(value: Option<&str>) -> Option<&str> {
    value.map(str::trim).filter(|v| !v.is_empty())
}

/// Role gate for mutations: admins may touch anything, an Uploader only the
/// videos they uploaded themselves. Also turns "no such video" into 404.
async fn authorize_video(state: &AppState, user: &AuthUser, id: &str) -> Result<(), ApiError> {
    let uploader = videos::video_uploader(&state.pool, id).await?;
    let Some(owner) = uploader else {
        return Err(ApiError::not_found("Video not found"));
    };
    if user.role == Role::Uploader && owner.as_deref() != Some(user.id.as_str()) {
        tracing::warn!(
            "Video mutation denied: {} ({}) is not owned by {}",
            id,
            owner.as_deref().unwrap_or("nobody"),
            user.username
        );
        return Err(ApiError::forbidden(
            "You may only modify videos you uploaded",
        ));
    }
    Ok(())
}

pub async fn list_videos(
    State(state): State<AppState>,
    Query(query): Query<VideoListQuery>,
) -> Result<impl IntoResponse, ApiError> {
    let limit = query
        .limit
        .filter(|l| *l > 0)
        .unwrap_or(DEFAULT_PAGE_LIMIT)
        .min(MAX_PAGE_LIMIT);
    let offset = query.offset.filter(|o| *o > 0).unwrap_or(0);

    let sort = match non_empty(query.sort.as_deref()) {
        None => None,
        Some("recent") => Some("recent"),
        Some(_) => {
            return Err(ApiError::bad_request(
                "invalid_filter",
                "sort must be recent",
            ))
        }
    };
    let orientation = match non_empty(query.orientation.as_deref()) {
        None => None,
        Some("portrait") => Some("portrait"),
        Some("landscape") => Some("landscape"),
        Some(_) => {
            return Err(ApiError::bad_request(
                "invalid_filter",
                "orientation must be portrait or landscape",
            ))
        }
    };

    let filter = videos::VideoFilter {
        folder_id: non_empty(query.folder_id.as_deref()),
        q: non_empty(query.q.as_deref()),
        pinned: flag(query.pinned.as_deref()),
        orientation,
        tag: non_empty(query.tag.as_deref()),
        uncategorized: flag(query.uncategorized.as_deref()),
        sort,
    };

    let (items, total) = videos::list_videos_page(&state.pool, &filter, limit, offset).await?;

    Ok(Json(Page {
        items,
        total,
        limit,
        offset,
    }))
}

// vidme-v020-route: GET /api/tags — public read, distinct tag + video count.
pub async fn list_tags(State(state): State<AppState>) -> Result<impl IntoResponse, ApiError> {
    let tags = videos::list_tags(&state.pool).await.map_err(|e| {
        tracing::error!("Tag list failed: {}", e);
        ApiError::internal()
    })?;
    Ok(Json(tags))
}

pub async fn get_video(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<impl IntoResponse, ApiError> {
    let video = videos::get_video(&state.pool, &id).await?;

    match video {
        Some(v) => Ok(Json(v)),
        None => Err(ApiError::not_found("Video not found")),
    }
}

pub async fn update_video(
    State(state): State<AppState>,
    Extension(user): Extension<AuthUser>,
    Path(id): Path<String>,
    Json(payload): Json<UpdateVideoPayload>,
) -> Result<impl IntoResponse, ApiError> {
    authorize_video(&state, &user, &id).await?;

    // vidme-audit-log (06-12-26): ambil nilai lama untuk log transisi.
    let before = videos::get_video(&state.pool, &id).await.ok().flatten();

    let updated = videos::update_video_details(&state.pool, &id, &payload)
        .await
        .map_err(|e| {
            tracing::error!("Video update failed: {} ({})", id, e);
            ApiError::internal()
        })?;

    match updated {
        Some(v) => {
            let mut changes: Vec<String> = Vec::new();
            if let Some(ref b) = before {
                if v.title != b.title {
                    changes.push(format!("title '{}' -> '{}'", b.title, v.title));
                }
                if v.folder_id != b.folder_id {
                    changes.push(format!("folder {:?} -> {:?}", b.folder_id, v.folder_id));
                }
                if v.tags != b.tags {
                    changes.push(format!("tags {:?} -> {:?}", b.tags, v.tags));
                }
            }
            if changes.is_empty() {
                tracing::info!(
                    "Video updated: {} '{}' (no effective change)",
                    v.id,
                    v.title
                );
            } else {
                tracing::info!(
                    "Video updated: {} '{}' [{}]",
                    v.id,
                    v.title,
                    changes.join(", ")
                );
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
            Err(ApiError::not_found("Video not found"))
        }
    }
}

pub async fn pin_video(
    State(state): State<AppState>,
    Extension(user): Extension<AuthUser>,
    Path(id): Path<String>,
    Json(payload): Json<PinVideoPayload>,
) -> Result<impl IntoResponse, ApiError> {
    authorize_video(&state, &user, &id).await?;

    let updated = videos::toggle_pin_video(&state.pool, &id, payload.is_pinned)
        .await
        .map_err(|e| {
            tracing::error!("Video pin failed: {} ({})", id, e);
            ApiError::internal()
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
            Err(ApiError::not_found("Video not found"))
        }
    }
}

pub async fn delete_video(
    State(state): State<AppState>,
    Extension(user): Extension<AuthUser>,
    Path(id): Path<String>,
) -> Result<impl IntoResponse, ApiError> {
    authorize_video(&state, &user, &id).await?;

    let video = videos::get_video(&state.pool, &id).await.map_err(|e| {
        tracing::error!("Video delete lookup failed: {} ({})", id, e);
        ApiError::internal()
    })?;

    let Some(v) = video else {
        tracing::warn!("Video delete: not found ({})", id);
        return Err(ApiError::not_found("Video not found"));
    };

    let deleted = videos::delete_video(&state.pool, &id).await.map_err(|e| {
        tracing::error!("Video delete failed: {} ({})", id, e);
        ApiError::internal()
    })?;

    if !deleted {
        tracing::warn!("Video delete: row already gone ({})", id);
        return Err(ApiError::not_found("Video not found"));
    }
    tracing::info!(
        "Video deleted: {} '{}' (filename={}, folder={:?}, {} bytes, by {})",
        v.id,
        v.title,
        v.filename,
        v.folder_id,
        v.size_bytes.unwrap_or(0),
        user.username
    );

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

    state.suggestions.on_video_deleted(&id).await;

    Ok(Json(serde_json::json!({ "success": true })))
}

pub async fn get_suggestions(State(state): State<AppState>) -> Result<impl IntoResponse, ApiError> {
    let list = state
        .suggestions
        .get_suggestions(&state.pool)
        .await
        .map_err(|e| {
            tracing::error!("Suggestions failed: {}", e);
            ApiError::internal()
        })?;
    Ok(Json(list))
}
