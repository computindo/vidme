use crate::{db, media::probe, state::AppState};
use axum::{
    body::Body,
    extract::{Request, State},
    http::{header, HeaderMap, Method, StatusCode},
    response::Response,
};
use base64::Engine;
use futures_util::StreamExt;
use std::path::PathBuf;
use tokio::fs::{self, File};
use tokio::io::AsyncWriteExt;
use tokio_util::io::ReaderStream;
use uuid::Uuid;

fn unsupported_media(msg: &str) -> Response {
    Response::builder()
        .status(StatusCode::UNSUPPORTED_MEDIA_TYPE)
        .body(Body::from(msg.to_string()))
        .unwrap()
}

fn esc_xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

// vidme-webdav-decode: `http::Uri::path()` keeps percent-encoding (%20 for space),
// while the legacy Node/Express backend decoded it. Decode before any filesystem use.
fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(h), Some(l)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                out.push(h * 16 + l);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

// vidme-webdav-encode: WebDAV hrefs must stay percent-encoded in PROPFIND XML.
fn percent_encode_path(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for &b in input.as_bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' | b'/' | b':' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

// vidme-webdav-token (17-12-26): kredensial Basic Auth = username + personal
// token milik user. Token di-hash SHA-256 dan dicocokkan ke tabel `webdav_tokens`
// (lihat crate::auth::verify_webdav_token) — tidak ada lagi shared credential
// hardcoded. Semua method (baca DAN tulis) wajib lolos check_auth di bawah.
async fn check_auth(headers: &HeaderMap, state: &AppState) -> bool {
    if let Some(auth) = headers.get(header::AUTHORIZATION) {
        if let Ok(auth_str) = auth.to_str() {
            if let Some(b64) = auth_str.strip_prefix("Basic ") {
                if let Ok(decoded) = base64::engine::general_purpose::STANDARD.decode(b64.trim()) {
                    if let Ok(cred) = String::from_utf8(decoded) {
                        let parts: Vec<&str> = cred.splitn(2, ':').collect();
                        if parts.len() == 2 {
                            return crate::auth::verify_webdav_token(
                                &state.pool,
                                parts[0],
                                parts[1],
                            )
                            .await
                            .map(|user| user.is_some())
                            .unwrap_or(false);
                        }
                    }
                }
            }
        }
    }
    false
}

fn auth_challenge() -> Response {
    Response::builder()
        .status(StatusCode::UNAUTHORIZED)
        .header(header::WWW_AUTHENTICATE, "Basic realm=\"VidMe WebDAV\"")
        .body(Body::empty())
        .unwrap()
}

pub async fn webdav_handler(
    State(state): State<AppState>,
    method: Method,
    headers: HeaderMap,
    req: Request,
) -> Response {
    if !check_auth(&headers, &state).await {
        // vidme-audit-log (06-12-26): auth gagal tercatat (tanpa kredensial).
        tracing::warn!("WebDAV auth failed: {}", req.uri().path());
        return auth_challenge();
    }

    let req_uri_path = req.uri().path().to_string();
    // vidme-webdav-decode: decode %20 dsb sebelum dipakai sebagai path filesystem.
    let sub_path = percent_decode(
        req_uri_path
            .strip_prefix("/webdav")
            .unwrap_or(&req_uri_path)
            .trim_matches('/'),
    )
    .trim_matches('/')
    .to_string();

    // vidme-webdav-decode: traversal guard (decode bisa memunculkan ".." dari %2E%2E)
    if sub_path.split('/').any(|seg| seg == "..") || sub_path.contains('\0') {
        return Response::builder()
            .status(StatusCode::BAD_REQUEST)
            .body(Body::from("Invalid path"))
            .unwrap();
    }

    let inbox_dir = format!("{}/webdav-inbox", state.config.storage_path);
    let _ = fs::create_dir_all(&inbox_dir).await;

    match method {
        Method::OPTIONS => Response::builder()
            .status(StatusCode::OK)
            .header("DAV", "1,2")
            .header("Allow", "OPTIONS, PROPFIND, GET, PUT, DELETE, MKCOL")
            .header("MS-Author-Via", "DAV")
            .body(Body::empty())
            .unwrap(),

        m if m.as_str() == "PROPFIND" => handle_propfind(&inbox_dir, &sub_path, &headers).await,

        m if m.as_str() == "MKCOL" => handle_mkcol(&state, &inbox_dir, &sub_path).await,

        Method::PUT => {
            // vidme-webdav-put-log (15-12-26): Content-Length ikut dicatat supaya
            // PUT yang putus di tengah bisa dibedakan dari PUT yang selesai.
            let declared_len = headers
                .get(header::CONTENT_LENGTH)
                .and_then(|h| h.to_str().ok())
                .and_then(|s| s.parse::<u64>().ok());
            handle_put(&state, &inbox_dir, &sub_path, req.into_body(), declared_len).await
        }

        Method::GET => handle_get(&inbox_dir, &sub_path).await,

        Method::DELETE => {
            let target_path = if sub_path.is_empty() {
                PathBuf::from(&inbox_dir)
            } else {
                PathBuf::from(&inbox_dir).join(&sub_path)
            };
            if fs::try_exists(&target_path).await.unwrap_or(false) {
                if let Ok(meta) = fs::metadata(&target_path).await {
                    let is_dir = meta.is_dir();
                    if is_dir {
                        let _ = fs::remove_dir_all(&target_path).await;
                    } else {
                        let _ = fs::remove_file(&target_path).await;
                    }
                    tracing::info!(
                        "WebDAV deleted: {} ({})",
                        sub_path,
                        if is_dir { "dir" } else { "file" }
                    );
                    return Response::builder()
                        .status(StatusCode::NO_CONTENT)
                        .body(Body::empty())
                        .unwrap();
                }
            }
            Response::builder()
                .status(StatusCode::NOT_FOUND)
                .body(Body::empty())
                .unwrap()
        }

        _ => Response::builder()
            .status(StatusCode::METHOD_NOT_ALLOWED)
            .body(Body::empty())
            .unwrap(),
    }
}

async fn handle_propfind(inbox_dir: &str, sub_path: &str, headers: &HeaderMap) -> Response {
    let target = if sub_path.is_empty() {
        PathBuf::from(inbox_dir)
    } else {
        PathBuf::from(inbox_dir).join(sub_path)
    };

    if !fs::try_exists(&target).await.unwrap_or(false) {
        return Response::builder()
            .status(StatusCode::NOT_FOUND)
            .body(Body::empty())
            .unwrap();
    }

    let meta = match fs::metadata(&target).await {
        Ok(m) => m,
        Err(_) => {
            return Response::builder()
                .status(StatusCode::INTERNAL_SERVER_ERROR)
                .body(Body::empty())
                .unwrap()
        }
    };

    let depth = headers
        .get("depth")
        .and_then(|d| d.to_str().ok())
        .unwrap_or("1");

    let mut responses = Vec::new();
    let href_base = if sub_path.is_empty() {
        "/webdav/".to_string()
    } else {
        format!("/webdav/{}/", percent_encode_path(sub_path))
    };

    if meta.is_dir() {
        responses.push(format!(
            "<D:response><D:href>{}</D:href><D:propstat><D:prop><D:displayname>{}</D:displayname><D:getcontentlength>0</D:getcontentlength><D:resourcetype><D:collection/></D:resourcetype></D:prop><D:status>HTTP/1.1 200 OK</D:status></D:propstat></D:response>",
            esc_xml(&href_base),
            esc_xml(target.file_name().and_then(|n| n.to_str()).unwrap_or(""))
        ));

        if depth != "0" {
            if let Ok(mut entries) = fs::read_dir(&target).await {
                while let Ok(Some(entry)) = entries.next_entry().await {
                    let file_name = entry.file_name().to_string_lossy().to_string();
                    if file_name.starts_with('.') || file_name.ends_with(".folderid") {
                        continue;
                    }
                    if let Ok(child_meta) = entry.metadata().await {
                        let is_dir = child_meta.is_dir();
                        let child_href = format!(
                            "{}{}{}",
                            href_base,
                            percent_encode_path(&file_name),
                            if is_dir { "/" } else { "" }
                        );
                        let size = if is_dir { 0 } else { child_meta.len() };
                        let rtype = if is_dir { "<D:collection/>" } else { "" };

                        responses.push(format!(
                            "<D:response><D:href>{}</D:href><D:propstat><D:prop><D:displayname>{}</D:displayname><D:getcontentlength>{}</D:getcontentlength><D:resourcetype>{}</D:resourcetype></D:prop><D:status>HTTP/1.1 200 OK</D:status></D:propstat></D:response>",
                            esc_xml(&child_href),
                            esc_xml(&file_name),
                            size,
                            rtype
                        ));
                    }
                }
            }
        }
    } else {
        let file_name = target.file_name().and_then(|n| n.to_str()).unwrap_or("");
        let href = format!("/webdav/{}", percent_encode_path(sub_path));
        responses.push(format!(
            "<D:response><D:href>{}</D:href><D:propstat><D:prop><D:displayname>{}</D:displayname><D:getcontentlength>{}</D:getcontentlength><D:resourcetype></D:resourcetype><D:getcontenttype>video/mp4</D:getcontenttype></D:prop><D:status>HTTP/1.1 200 OK</D:status></D:propstat></D:response>",
            esc_xml(&href),
            esc_xml(file_name),
            meta.len()
        ));
    }

    let xml = format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<D:multistatus xmlns:D=\"DAV:\">\n{}\n</D:multistatus>",
        responses.join("\n")
    );

    Response::builder()
        .status(StatusCode::MULTI_STATUS)
        .header(header::CONTENT_TYPE, "application/xml; charset=utf-8")
        .body(Body::from(xml))
        .unwrap()
}

async fn handle_mkcol(state: &AppState, inbox_dir: &str, sub_path: &str) -> Response {
    if sub_path.is_empty() {
        return Response::builder()
            .status(StatusCode::BAD_REQUEST)
            .body(Body::empty())
            .unwrap();
    }

    let parts: Vec<&str> = sub_path.split('/').filter(|s| !s.is_empty()).collect();
    let folder_name = parts.last().unwrap();

    let dir_path = PathBuf::from(inbox_dir).join(sub_path);
    if fs::try_exists(&dir_path).await.unwrap_or(false) {
        return Response::builder()
            .status(StatusCode::METHOD_NOT_ALLOWED)
            .body(Body::empty())
            .unwrap();
    }

    let _ = fs::create_dir_all(&dir_path).await;

    tracing::info!("WebDAV MKCOL: {}", sub_path);

    // Insert ke DB folders
    let folder_id = Uuid::new_v4().to_string();
    let _ = db::folders::create_folder(&state.pool, &folder_id, folder_name, None).await;

    Response::builder()
        .status(StatusCode::CREATED)
        .body(Body::empty())
        .unwrap()
}

async fn handle_put(
    state: &AppState,
    inbox_dir: &str,
    sub_path: &str,
    body: Body,
    declared_len: Option<u64>,
) -> Response {
    if sub_path.is_empty() {
        return Response::builder()
            .status(StatusCode::BAD_REQUEST)
            .body(Body::empty())
            .unwrap();
    }

    let target_path = PathBuf::from(inbox_dir).join(sub_path);
    // Write to hidden tmp file `.<basename>.<rand>.uploading` in the SAME directory
    // as target, so the watcher skip (`starts_with('.')`) ignores it while streaming.
    // vidme-webdav-tmp-unique (15-12-26): suffix acak per request — dulu nama tmp
    // deterministik `.{basename}.uploading`, dua PUT nama sama yang overlap (retry
    // cepat setelah koneksi putus) saling menimpa file yang sama -> probe gagal 415.
    let basename = target_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("upload")
        .to_string();
    let parent_dir = target_path
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from(inbox_dir));
    if let Some(parent) = target_path.parent() {
        let _ = fs::create_dir_all(parent).await;
    }
    let tmp_path = parent_dir.join(format!(
        ".{}.{}.uploading",
        basename,
        &Uuid::new_v4().to_string()[..8]
    ));

    let mut file = match File::create(&tmp_path).await {
        Ok(f) => f,
        Err(e) => {
            tracing::error!("WebDAV PUT open tmp failed: {} ({})", sub_path, e);
            tracing::error!("WebDAV PUT tmp create error: {}", e);
            return Response::builder()
                .status(StatusCode::INTERNAL_SERVER_ERROR)
                .body(Body::from("Internal server error"))
                .unwrap();
        }
    };

    // vidme-webdav-put-log (15-12-26): PUT mulai tercatat (nama + panjang yang diklaim).
    let started = std::time::Instant::now();
    let mut received: u64 = 0;
    tracing::info!(
        "WebDAV PUT start: {} (declared {:?})",
        sub_path,
        declared_len
    );

    let mut stream = body.into_data_stream();
    while let Some(chunk_res) = stream.next().await {
        match chunk_res {
            Ok(chunk) => {
                received += chunk.len() as u64;
                if let Err(e) = file.write_all(&chunk).await {
                    drop(file);
                    let _ = fs::remove_file(&tmp_path).await;
                    tracing::error!(
                        "WebDAV PUT write failed: {} after {} bytes: {}",
                        sub_path,
                        received,
                        e
                    );
                    return Response::builder()
                        .status(StatusCode::INTERNAL_SERVER_ERROR)
                        .body(Body::from("Internal server error"))
                        .unwrap();
                }
            }
            Err(e) => {
                drop(file);
                let _ = fs::remove_file(&tmp_path).await;
                // Klien menutup koneksi sebelum body selesai (pola 400 nginx-level).
                tracing::warn!(
                    "WebDAV PUT aborted: {} after {} bytes in {} ms: {}",
                    sub_path,
                    received,
                    started.elapsed().as_millis(),
                    e
                );
                return Response::builder()
                    .status(StatusCode::BAD_REQUEST)
                    .body(Body::from("Upload aborted"))
                    .unwrap();
            }
        }
    }

    let _ = file.flush().await;
    drop(file);

    // Probe tmp file; invalid video or disallowed codec -> delete tmp, 415
    let tmp_str = tmp_path.to_string_lossy().to_string();
    match probe::probe_video(&tmp_str).await {
        Ok(meta) => {
            let codec = meta.codec.as_deref().unwrap_or("unknown").to_string();
            if !probe::is_codec_allowed(&codec) {
                let _ = fs::remove_file(&tmp_path).await;
                tracing::warn!(
                    "WebDAV PUT rejected (codec {}): {} after {} bytes in {} ms",
                    codec,
                    sub_path,
                    received,
                    started.elapsed().as_millis()
                );
                return unsupported_media(&format!(
                    "Only H.264 video is accepted (got: {})",
                    codec
                ));
            }
        }
        Err(e) => {
            let _ = fs::remove_file(&tmp_path).await;
            tracing::warn!(
                "WebDAV PUT rejected (invalid video): {} after {} bytes in {} ms: {}",
                sub_path,
                received,
                started.elapsed().as_millis(),
                e
            );
            return unsupported_media(&format!("Invalid video file: {}", e));
        }
    }

    // Sidecar write after successful probe, targeting final path
    if let Some(parent) = target_path.parent() {
        if let Some(parent_name) = parent.file_name().and_then(|n| n.to_str()) {
            if parent_name != "webdav-inbox" && !parent_name.is_empty() {
                if let Ok(Some(row)) =
                    sqlx::query_as::<_, (String,)>("SELECT id FROM folders WHERE name = ?")
                        .bind(parent_name)
                        .fetch_optional(&state.pool)
                        .await
                {
                    let sidecar = format!("{}.folderid", target_path.display());
                    let _ = fs::write(&sidecar, row.0).await;
                }
            }
        }
    }

    if let Err(e) = fs::rename(&tmp_path, &target_path).await {
        let _ = fs::remove_file(&tmp_path).await;
        tracing::error!("WebDAV PUT rename failed: {} ({})", sub_path, e);
        return Response::builder()
            .status(StatusCode::INTERNAL_SERVER_ERROR)
            .body(Body::from("Internal server error"))
            .unwrap();
    }

    let final_size = fs::metadata(&target_path)
        .await
        .map(|m| m.len())
        .unwrap_or(0);
    tracing::info!(
        "WebDAV PUT complete: {} ({} bytes, {} ms)",
        sub_path,
        final_size,
        started.elapsed().as_millis()
    );

    Response::builder()
        .status(StatusCode::CREATED)
        .body(Body::empty())
        .unwrap()
}

async fn handle_get(inbox_dir: &str, sub_path: &str) -> Response {
    // Directory listing for root/subdir: JSON + text lines listing all folders/files
    // so browser (GET) can browse the inbox without PROPFIND.
    let is_root_or_dir = if sub_path.is_empty() {
        true
    } else {
        let p = PathBuf::from(inbox_dir).join(sub_path);
        p.is_dir()
    };

    if is_root_or_dir {
        let target = if sub_path.is_empty() {
            PathBuf::from(inbox_dir)
        } else {
            PathBuf::from(inbox_dir).join(sub_path)
        };

        match fs::read_dir(&target).await {
            Ok(mut entries) => {
                let mut folders = Vec::new();
                let mut files = Vec::new();
                let mut json_folders = Vec::new();
                let mut json_files = Vec::new();

                while let Ok(Some(entry)) = entries.next_entry().await {
                    let name = entry.file_name().to_string_lossy().to_string();
                    if name.starts_with('.') || name.ends_with(".folderid") {
                        continue;
                    }
                    if let Ok(meta) = entry.metadata().await {
                        if let Ok(ft) = entry.file_type().await {
                            if ft.is_dir() {
                                folders.push(name.clone());
                                json_folders.push(serde_json::json!({
                                    "name": name,
                                    "type": "folder",
                                    "size": 0
                                }));
                            } else if ft.is_file() {
                                let size = meta.len();
                                files.push(name.clone());
                                json_files.push(serde_json::json!({
                                    "name": name,
                                    "type": "file",
                                    "size": size
                                }));
                            }
                        }
                    }
                }

                folders.sort();
                files.sort();

                // JSON response (primary)
                let payload = serde_json::json!({
                    "path": if sub_path.is_empty() { "/webdav/".to_string() } else { format!("/webdav/{}/", sub_path) },
                    "folders": json_folders,
                    "files": json_files,
                    "count": folders.len() + files.len()
                });
                let json_str = payload.to_string();

                Response::builder()
                    .status(StatusCode::OK)
                    .header(header::CONTENT_TYPE, "application/json; charset=utf-8")
                    .body(Body::from(json_str))
                    .unwrap()
            }
            Err(_) => Response::builder()
                .status(StatusCode::NOT_FOUND)
                .body(Body::from("Not Found"))
                .unwrap(),
        }
    } else {
        let target = PathBuf::from(inbox_dir).join(sub_path);
        if let Ok(file) = File::open(&target).await {
            let stream = ReaderStream::new(file);
            Response::builder()
                .status(StatusCode::OK)
                .body(Body::from_stream(stream))
                .unwrap()
        } else {
            Response::builder()
                .status(StatusCode::NOT_FOUND)
                .body(Body::empty())
                .unwrap()
        }
    }
}
