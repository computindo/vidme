use axum::{
    body::Body,
    extract::{Path, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::Response,
};
use std::path::{Component, Path as StdPath, PathBuf};
use tokio::fs::File;
use tokio_util::io::ReaderStream;
use uuid::Uuid;

use crate::error::ApiError;
use crate::state::AppState;

/// Semua handler stream hanya menerima UUID kanonik. Id mentah dari URL tidak
/// pernah ikut membentuk path file sebelum lewat `Uuid::parse_str`.
pub(crate) fn parse_video_id(id: &str) -> Result<String, ApiError> {
    Uuid::parse_str(id)
        .map(|u| u.to_string())
        .map_err(|_| ApiError::bad_request("invalid_id", "Invalid video id"))
}

fn header_value(raw: &str) -> Result<HeaderValue, ApiError> {
    HeaderValue::from_str(raw).map_err(|_| ApiError::internal())
}

/// Path file di dalam `base_dir`; menolak traversal (`..`), separator, NUL, dan
/// nama yang bukan satu komponen Normal.
fn safe_path(base_dir: &str, file_name: &str) -> Option<PathBuf> {
    if file_name.is_empty()
        || file_name.contains('\0')
        || file_name.contains('/')
        || file_name.contains('\\')
        || file_name.contains("..")
    {
        return None;
    }

    let mut comps = StdPath::new(file_name).components();
    match (comps.next(), comps.next()) {
        (Some(Component::Normal(_)), None) => {}
        _ => return None,
    }

    let base = StdPath::new(base_dir);
    let resolved = base.join(file_name);
    if resolved.starts_with(base) {
        Some(resolved)
    } else {
        None
    }
}

enum RangeOutcome {
    /// Header tidak bisa dipahami / multi-range -> layani 200 penuh.
    Ignore,
    Satisfiable(u64, u64),
    /// 416.
    Unsatisfiable,
}

/// RFC 9110 single range, sudah di-clamp ke ukuran file.
fn parse_range(raw: &str, len: u64) -> RangeOutcome {
    let Some(spec) = raw.trim().strip_prefix("bytes=") else {
        return RangeOutcome::Ignore;
    };
    let spec = match spec.split(',').next() {
        Some(s) => s.trim(),
        None => return RangeOutcome::Ignore,
    };
    if len == 0 {
        return RangeOutcome::Unsatisfiable;
    }
    let Some((first, last)) = spec.split_once('-') else {
        return RangeOutcome::Ignore;
    };
    let (first, last) = (first.trim(), last.trim());

    if first.is_empty() {
        // Suffix range: `bytes=-N` = N byte terakhir.
        let Ok(n) = last.parse::<u64>() else {
            return RangeOutcome::Ignore;
        };
        if n == 0 {
            return RangeOutcome::Unsatisfiable;
        }
        let n = n.min(len);
        return RangeOutcome::Satisfiable(len - n, len - 1);
    }

    let Ok(start) = first.parse::<u64>() else {
        return RangeOutcome::Ignore;
    };
    if start >= len {
        return RangeOutcome::Unsatisfiable;
    }
    let end = if last.is_empty() {
        len - 1
    } else {
        match last.parse::<u64>() {
            Ok(e) => e.min(len - 1),
            Err(_) => return RangeOutcome::Ignore,
        }
    };
    if end < start {
        return RangeOutcome::Unsatisfiable;
    }
    RangeOutcome::Satisfiable(start, end)
}

pub async fn stream_video(
    State(state): State<AppState>,
    Path(id): Path<String>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let id = parse_video_id(&id)?;
    let transcoded_dir = format!("{}/transcoded", state.config.storage_path);
    let file_path = safe_path(&transcoded_dir, &format!("{}.mp4", id))
        .ok_or_else(|| ApiError::bad_request("invalid_id", "Invalid video id"))?;

    let mut file = File::open(&file_path)
        .await
        .map_err(|_| ApiError::not_found("Video file not found"))?;

    let len = file
        .metadata()
        .await
        .map_err(|_| ApiError::internal())?
        .len();

    // File kosong: jangan pernah menghitung `len - 1`.
    if len == 0 {
        return Err(ApiError::new(
            StatusCode::RANGE_NOT_SATISFIABLE,
            "range_not_satisfiable",
            "Video file is empty",
        ));
    }

    if let Some(raw_range) = headers.get(header::RANGE).and_then(|v| v.to_str().ok()) {
        match parse_range(raw_range, len) {
            RangeOutcome::Unsatisfiable => {
                return Response::builder()
                    .status(StatusCode::RANGE_NOT_SATISFIABLE)
                    .header(
                        header::CONTENT_RANGE,
                        header_value(&format!("bytes */{}", len))?,
                    )
                    .header(header::ACCEPT_RANGES, "bytes")
                    .body(Body::empty())
                    .map_err(|_| ApiError::internal());
            }
            RangeOutcome::Satisfiable(start, end) => {
                use tokio::io::{AsyncReadExt, AsyncSeekExt, SeekFrom};
                file.seek(SeekFrom::Start(start))
                    .await
                    .map_err(|_| ApiError::internal())?;

                let content_length = end - start + 1;
                let stream = ReaderStream::new(file.take(content_length));
                let body = Body::from_stream(stream);

                return Response::builder()
                    .status(StatusCode::PARTIAL_CONTENT)
                    .header(header::CONTENT_TYPE, "video/mp4")
                    .header(header::ACCEPT_RANGES, "bytes")
                    .header(
                        header::CONTENT_LENGTH,
                        header_value(&content_length.to_string())?,
                    )
                    .header(
                        header::CONTENT_RANGE,
                        header_value(&format!("bytes {}-{}/{}", start, end, len))?,
                    )
                    .body(body)
                    .map_err(|_| ApiError::internal());
            }
            RangeOutcome::Ignore => {}
        }
    }

    // Default: full video (200 OK)
    let stream = ReaderStream::new(file);
    let body = Body::from_stream(stream);

    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "video/mp4")
        .header(header::ACCEPT_RANGES, "bytes")
        .header(header::CONTENT_LENGTH, header_value(&len.to_string())?)
        .body(body)
        .map_err(|_| ApiError::internal())
}

pub async fn get_thumb(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Response, ApiError> {
    let id = parse_video_id(&id)?;
    let thumb_dir = format!("{}/thumbnails", state.config.storage_path);
    let path = safe_path(&thumb_dir, &format!("{}.jpg", id))
        .ok_or_else(|| ApiError::bad_request("invalid_id", "Invalid video id"))?;

    serve_static(&path, "image/jpeg").await
}

pub async fn get_storyboard(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Response, ApiError> {
    let id = parse_video_id(&id)?;
    let thumb_dir = format!("{}/thumbnails", state.config.storage_path);
    let path = safe_path(&thumb_dir, &format!("{}.storyboard.jpg", id))
        .ok_or_else(|| ApiError::bad_request("invalid_id", "Invalid video id"))?;

    if matches!(tokio::fs::try_exists(&path).await, Ok(true)) {
        serve_static(&path, "image/jpeg").await
    } else {
        // Fallback 302 ke thumbnail biasa
        // vidme-cache-headers (10-12-26): redirect tidak boleh disimpan browser —
        // respons "storyboard belum ada" tidak boleh nempel setelah file dibuat.
        Response::builder()
            .status(StatusCode::FOUND)
            .header(header::LOCATION, header_value(&format!("/thumb/{}", id))?)
            .header(header::CACHE_CONTROL, "no-store")
            .body(Body::empty())
            .map_err(|_| ApiError::internal())
    }
}

pub async fn get_clip(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Response, ApiError> {
    let id = parse_video_id(&id)?;
    let thumb_dir = format!("{}/thumbnails", state.config.storage_path);

    if let Some(mp4_path) = safe_path(&thumb_dir, &format!("{}.clip.mp4", id)) {
        if matches!(tokio::fs::try_exists(&mp4_path).await, Ok(true)) {
            return serve_static(&mp4_path, "video/mp4").await;
        }
    }
    if let Some(webm_path) = safe_path(&thumb_dir, &format!("{}.clip.webm", id)) {
        if matches!(tokio::fs::try_exists(&webm_path).await, Ok(true)) {
            return serve_static(&webm_path, "video/webm").await;
        }
    }

    Err(ApiError::not_found("Clip not found"))
}

async fn serve_static(path: &StdPath, content_type: &str) -> Result<Response, ApiError> {
    let file = File::open(path)
        .await
        .map_err(|_| ApiError::not_found("File not found"))?;

    let stream = ReaderStream::new(file);
    let body = Body::from_stream(stream);

    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, content_type)
        // vidme-cache-headers (10-12-26): thumb/storyboard/clip/cover bisa berubah
        // di URL yang sama selama masa proses (storyboard terbit setelah thumb
        // ter-serve via redirect) — paksa revalidasi, jangan asal cache.
        .header(header::CACHE_CONTROL, "no-cache")
        .body(body)
        .map_err(|_| ApiError::internal())
}

/// Kompatibilitas untuk pemanggil lama (cover album) yang masih memakai
/// kontrak error tuple; handler stream sendiri memakai `ApiError`.
pub(crate) async fn serve_static_file(
    path: &StdPath,
    content_type: &str,
) -> Result<Response, (StatusCode, String)> {
    serve_static(path, content_type)
        .await
        .map_err(|e| (e.status, e.message))
}
