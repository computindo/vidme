use crate::{
    auth::AuthUser,
    db::{
        folders,
        folders::FolderError,
        models::{CreateFolderPayload, UpdateFolderPayload},
    },
    error::ApiError,
    state::AppState,
};
use axum::{
    extract::{Path, State},
    http::StatusCode,
    response::IntoResponse,
    Extension, Json,
};
use uuid::Uuid;

pub async fn list_folders(State(state): State<AppState>) -> Result<impl IntoResponse, ApiError> {
    let tree = folders::list_folders_tree(&state.pool).await.map_err(|e| {
        tracing::error!("Folder list failed: {}", e);
        ApiError::internal()
    })?;
    Ok(Json(tree))
}

pub async fn create_folder(
    State(state): State<AppState>,
    Extension(user): Extension<AuthUser>,
    Json(payload): Json<CreateFolderPayload>,
) -> Result<impl IntoResponse, ApiError> {
    let folder_id = Uuid::new_v4().to_string();
    let folder = folders::create_folder(
        &state.pool,
        &folder_id,
        &payload.name,
        payload.parent_id.as_deref(),
    )
    .await
    .map_err(|e| {
        tracing::error!("Folder create failed: {} ({})", payload.name, e);
        ApiError::internal()
    })?;

    tracing::info!(
        "Folder created: {} '{}' parent={:?} by {}",
        folder.id,
        folder.name,
        folder.parent_id,
        user.username
    );
    // vidme-folder-sse (07-12-26): beritahu semua tab ada folder baru.
    // Payload cukup id — frontend refetch daftar folder.
    let _ = state.sse_tx.send(
        serde_json::json!({
            "type": "folder:created",
            "id": folder.id
        })
        .to_string(),
    );
    Ok((StatusCode::CREATED, Json(folder)))
}

pub async fn update_folder(
    State(state): State<AppState>,
    Extension(user): Extension<AuthUser>,
    Path(id): Path<String>,
    Json(payload): Json<UpdateFolderPayload>,
) -> Result<impl IntoResponse, ApiError> {
    // vidme-audit-log (06-12-26): nilai lama untuk log transisi.
    let before = folders::get_folder(&state.pool, &id).await.ok().flatten();

    let updated = folders::update_folder(&state.pool, &id, &payload)
        .await
        .map_err(|e| match e {
            // Client mistakes (self-parent / cycle) are 400s, not 500s.
            FolderError::SelfParent => ApiError::new(
                StatusCode::BAD_REQUEST,
                "folder_self_parent",
                "Cannot set folder as its own parent",
            ),
            FolderError::Cycle => ApiError::new(
                StatusCode::BAD_REQUEST,
                "folder_cycle",
                "Circular folder reference detected",
            ),
            FolderError::Db(err) => {
                tracing::error!("Folder update failed: {} ({})", id, err);
                ApiError::internal()
            }
        })?;

    match updated {
        Some(f) => {
            match &before {
                Some(b) if b.name != f.name && b.parent_id != f.parent_id => {
                    tracing::info!(
                        "Folder updated: {} name '{}' -> '{}', parent {:?} -> {:?} by {}",
                        f.id,
                        b.name,
                        f.name,
                        b.parent_id,
                        f.parent_id,
                        user.username
                    )
                }
                Some(b) if b.name != f.name => {
                    tracing::info!(
                        "Folder updated: {} name '{}' -> '{}' by {}",
                        f.id,
                        b.name,
                        f.name,
                        user.username
                    )
                }
                Some(b) if b.parent_id != f.parent_id => {
                    tracing::info!(
                        "Folder updated: {} '{}' parent {:?} -> {:?} by {}",
                        f.id,
                        f.name,
                        b.parent_id,
                        f.parent_id,
                        user.username
                    )
                }
                _ => tracing::info!(
                    "Folder updated: {} '{}' (no effective change)",
                    f.id,
                    f.name
                ),
            }
            // vidme-folder-sse (07-12-26): rename / pindah parent langsung terlihat.
            let _ = state.sse_tx.send(
                serde_json::json!({
                    "type": "folder:updated",
                    "id": f.id
                })
                .to_string(),
            );
            Ok(Json(f))
        }
        None => {
            tracing::warn!("Folder update: not found ({})", id);
            Err(ApiError::not_found("Folder not found"))
        }
    }
}

pub async fn delete_folder(
    State(state): State<AppState>,
    Extension(user): Extension<AuthUser>,
    Path(id): Path<String>,
) -> Result<impl IntoResponse, ApiError> {
    // vidme-audit-log (06-12-26): nama sebelum terhapus untuk log.
    let before = folders::get_folder(&state.pool, &id).await.ok().flatten();

    let deleted = folders::delete_folder(&state.pool, &id)
        .await
        .map_err(|e| {
            tracing::error!("Folder delete failed: {} ({})", id, e);
            ApiError::internal()
        })?;

    if deleted {
        tracing::info!(
            "Folder deleted: {} '{}' parent={:?} by {}",
            id,
            before.as_ref().map(|b| b.name.as_str()).unwrap_or("?"),
            before.as_ref().and_then(|b| b.parent_id.as_deref()),
            user.username
        );
        // vidme-folder-sse (07-12-26): semua tab menghapus row ini (dulu stale
        // sampai reload — akar keluhan "folder terhapus masih ada di GUI").
        let _ = state.sse_tx.send(
            serde_json::json!({
                "type": "folder:deleted",
                "id": id
            })
            .to_string(),
        );
        Ok(Json(serde_json::json!({ "success": true })))
    } else {
        tracing::warn!("Folder delete: not found ({})", id);
        Err(ApiError::not_found("Folder not found"))
    }
}
