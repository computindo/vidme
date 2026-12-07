use axum::{
    extract::{Path, State},
    http::StatusCode,
    response::IntoResponse,
    Json,
};
use uuid::Uuid;
use crate::{
    db::{
        folders,
        models::{CreateFolderPayload, UpdateFolderPayload},
    },
    state::AppState,
};

pub async fn list_folders(
    State(state): State<AppState>,
) -> Result<impl IntoResponse, (StatusCode, String)> {
    let tree = folders::list_folders_tree(&state.pool)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    Ok(Json(tree))
}

pub async fn create_folder(
    State(state): State<AppState>,
    Json(payload): Json<CreateFolderPayload>,
) -> Result<impl IntoResponse, (StatusCode, String)> {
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
        (StatusCode::INTERNAL_SERVER_ERROR, e.to_string())
    })?;

    tracing::info!("Folder created: {} '{}' parent={:?}", folder.id, folder.name, folder.parent_id);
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
    Path(id): Path<String>,
    Json(payload): Json<UpdateFolderPayload>,
) -> Result<impl IntoResponse, (StatusCode, String)> {
    // vidme-audit-log (06-12-26): nilai lama untuk log transisi.
    let before = folders::get_folder(&state.pool, &id).await.ok().flatten();

    let updated = folders::update_folder(&state.pool, &id, &payload)
        .await
        .map_err(|e| {
            tracing::error!("Folder update failed: {} ({})", id, e);
            (StatusCode::INTERNAL_SERVER_ERROR, e.to_string())
        })?;

    match updated {
        Some(f) => {
            match &before {
                Some(b) if b.name != f.name && b.parent_id != f.parent_id => {
                    tracing::info!(
                        "Folder updated: {} name '{}' -> '{}', parent {:?} -> {:?}",
                        f.id, b.name, f.name, b.parent_id, f.parent_id
                    )
                }
                Some(b) if b.name != f.name => {
                    tracing::info!("Folder updated: {} name '{}' -> '{}'", f.id, b.name, f.name)
                }
                Some(b) if b.parent_id != f.parent_id => {
                    tracing::info!(
                        "Folder updated: {} '{}' parent {:?} -> {:?}",
                        f.id, f.name, b.parent_id, f.parent_id
                    )
                }
                _ => tracing::info!("Folder updated: {} '{}' (no effective change)", f.id, f.name),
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
            Err((StatusCode::NOT_FOUND, "Folder not found".to_string()))
        }
    }
}

pub async fn delete_folder(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<impl IntoResponse, (StatusCode, String)> {
    // vidme-audit-log (06-12-26): nama sebelum terhapus untuk log.
    let before = folders::get_folder(&state.pool, &id).await.ok().flatten();

    let deleted = folders::delete_folder(&state.pool, &id)
        .await
        .map_err(|e| {
            tracing::error!("Folder delete failed: {} ({})", id, e);
            (StatusCode::INTERNAL_SERVER_ERROR, e.to_string())
        })?;

    if deleted {
        tracing::info!(
            "Folder deleted: {} '{}' parent={:?}",
            id,
            before.as_ref().map(|b| b.name.as_str()).unwrap_or("?"),
            before.as_ref().and_then(|b| b.parent_id.as_deref())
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
        Err((StatusCode::NOT_FOUND, "Folder not found".to_string()))
    }
}
