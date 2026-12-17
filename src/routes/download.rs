use async_zip::{base::write::ZipFileWriter, Compression, ZipEntryBuilder};
use axum::{
    body::Body,
    extract::{Path, State},
    http::{header, HeaderValue, StatusCode},
    response::Response,
    Json,
};
use serde::Deserialize;
use std::collections::HashMap;
use std::path::Path as StdPath;
use tokio::fs::File;
use tokio_util::io::ReaderStream;

use crate::error::ApiError;
use crate::{db::videos, state::AppState};

#[derive(Deserialize)]
pub struct BulkDownloadPayload {
    pub ids: Vec<String>,
}

/// Nama file aman untuk dipakai di path dan di header `Content-Disposition`:
/// kutip, separator path, karakter kontrol (CR/LF), dan karakter terlarang
/// Windows diganti '_'; nama kosong jatuh ke "video".
fn sanitize_filename(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| match c {
            '"' | '/' | '\\' | ':' | '*' | '?' | '<' | '>' | '|' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect();
    let trimmed = cleaned.trim().trim_matches('.').trim();
    let fallback = if trimmed.is_empty() { "video" } else { trimmed };
    fallback.chars().take(120).collect()
}

fn content_disposition(name: &str) -> HeaderValue {
    HeaderValue::from_str(&format!("attachment; filename=\"{}\"", name))
        .unwrap_or_else(|_| HeaderValue::from_static("attachment; filename=\"video\""))
}

/// Gabungkan direktori + nama file tunggal; tolak apa pun yang bisa keluar
/// dari direktori tersebut.
fn safe_join(dir: &str, file_name: &str) -> Option<String> {
    if file_name.is_empty()
        || file_name.contains('\0')
        || file_name.contains('/')
        || file_name.contains('\\')
        || file_name.contains("..")
    {
        return None;
    }
    Some(format!("{}/{}", dir.trim_end_matches('/'), file_name))
}

/// Ekstensi asli dari file sumber (transcoded selalu .mp4, original ikut
/// ekstensi filename yang tersimpan).
fn extension_of(path: &str) -> String {
    StdPath::new(path)
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .filter(|e| !e.is_empty() && e.len() <= 5 && e.chars().all(|c| c.is_ascii_alphanumeric()))
        .unwrap_or_else(|| "mp4".to_string())
}

/// Pilih transcoded (.mp4) bila ada, kalau tidak original.
async fn resolve_source(storage_path: &str, video_filename: &str, id: &str) -> Option<String> {
    if let Some(transcoded) = safe_join(
        &format!("{}/transcoded", storage_path),
        &format!("{}.mp4", id),
    ) {
        if matches!(tokio::fs::try_exists(&transcoded).await, Ok(true)) {
            return Some(transcoded);
        }
    }
    let original = safe_join(&format!("{}/original", storage_path), video_filename)?;
    if matches!(tokio::fs::try_exists(&original).await, Ok(true)) {
        return Some(original);
    }
    None
}

pub async fn download_single(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Response, ApiError> {
    let video = videos::get_video(&state.pool, &id)
        .await?
        .ok_or_else(|| ApiError::not_found("Video not found"))?;

    let file_path = resolve_source(&state.config.storage_path, &video.filename, &id)
        .await
        .ok_or_else(|| ApiError::not_found("Video file not found"))?;

    let file = File::open(&file_path)
        .await
        .map_err(|_| ApiError::not_found("Video file not found"))?;

    let file_size = file
        .metadata()
        .await
        .map_err(|_| ApiError::internal())?
        .len();

    let download_name = format!(
        "{}.{}",
        sanitize_filename(&video.title),
        extension_of(&file_path)
    );

    tracing::info!(
        "Video downloaded: {} '{}' ({} bytes)",
        video.id,
        video.title,
        file_size
    );

    let stream = ReaderStream::new(file);
    let body = Body::from_stream(stream);

    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "video/mp4")
        .header(
            header::CONTENT_DISPOSITION,
            content_disposition(&download_name),
        )
        .header(header::CONTENT_LENGTH, file_size.to_string())
        .body(body)
        .map_err(|_| ApiError::internal())
}

pub async fn bulk_download(
    State(state): State<AppState>,
    Json(payload): Json<BulkDownloadPayload>,
) -> Result<Response, ApiError> {
    let ids: Vec<String> = payload.ids.into_iter().take(50).collect();
    let requested_count = ids.len();
    if ids.is_empty() {
        return Err(ApiError::bad_request(
            "invalid_request",
            "No video IDs provided",
        ));
    }

    let mut files_to_zip: Vec<(String, String)> = Vec::new();
    let mut seen_names: HashMap<String, u32> = HashMap::new();

    for id in ids {
        if let Ok(Some(video)) = videos::get_video(&state.pool, &id).await {
            let Some(real_path) =
                resolve_source(&state.config.storage_path, &video.filename, &id).await
            else {
                continue;
            };

            let ext = extension_of(&real_path);
            let clean_title = sanitize_filename(&video.title);
            let key = format!("{}.{}", clean_title.to_lowercase(), ext);
            let count = seen_names.entry(key).or_insert(0);
            *count += 1;
            let n = *count;
            let entry_name = if n == 1 {
                format!("{}.{}", clean_title, ext)
            } else {
                format!("{} ({}).{}", clean_title, n, ext)
            };
            files_to_zip.push((entry_name, real_path));
        }
    }

    if files_to_zip.is_empty() {
        tracing::warn!(
            "Bulk download: no files found (requested={})",
            requested_count
        );
        return Err(ApiError::not_found("No files found for download"));
    }

    tracing::info!(
        "Bulk download: requested={} files={}",
        requested_count,
        files_to_zip.len()
    );

    let (writer, reader) = tokio::io::duplex(64 * 1024);

    tokio::spawn(async move {
        use futures_util::AsyncWriteExt;
        use tokio::io::AsyncReadExt;

        let mut zip = ZipFileWriter::with_tokio(writer);
        // Buffer di heap, dipakai ulang untuk semua entri.
        let mut buf = vec![0u8; 64 * 1024];
        let mut aborted = false;

        for (name, path) in files_to_zip {
            let mut file = match File::open(&path).await {
                Ok(f) => f,
                Err(e) => {
                    tracing::error!("Bulk download: cannot open {}: {}", path, e);
                    aborted = true;
                    break;
                }
            };

            // MP4/ZIP entry sudah terkompresi: Stored jauh lebih murah dari Deflate.
            let builder = ZipEntryBuilder::new(name.clone().into(), Compression::Stored);
            let mut entry_writer = match zip.write_entry_stream(builder).await {
                Ok(w) => w,
                Err(e) => {
                    tracing::error!("Bulk download: cannot start entry {}: {}", name, e);
                    aborted = true;
                    break;
                }
            };

            loop {
                match file.read(&mut buf).await {
                    Ok(0) => break,
                    Ok(n) => {
                        if let Err(e) = entry_writer.write_all(&buf[..n]).await {
                            tracing::error!("Bulk download: write failed for {}: {}", name, e);
                            aborted = true;
                            break;
                        }
                    }
                    Err(e) => {
                        // Jangan pernah menutup entri dengan data terpotong diam-diam:
                        // log, lalu hentikan seluruh zip (client lihat zip rusak).
                        tracing::error!("Bulk download: read error for {}: {}", path, e);
                        aborted = true;
                        break;
                    }
                }
            }

            if aborted {
                break;
            }
            if let Err(e) = entry_writer.close().await {
                tracing::error!("Bulk download: close failed for {}: {}", name, e);
                aborted = true;
                break;
            }
        }

        if aborted {
            tracing::error!("Bulk download aborted; zip stream ditutup apa adanya");
            // Drop `zip` tanpa close: stream berhenti, client menerima zip tidak valid
            // (lebih baik daripada zip "valid" yang isinya terpotong).
        } else if let Err(e) = zip.close().await {
            tracing::error!("Bulk download: zip close failed: {}", e);
        }
    });

    let stream = ReaderStream::new(reader);
    let body = Body::from_stream(stream);

    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "application/zip")
        .header(
            header::CONTENT_DISPOSITION,
            "attachment; filename=\"vidme-download.zip\"",
        )
        .body(body)
        .map_err(|_| ApiError::internal())
}
