use crate::config::Config;
use crate::db;
use crate::db::models::VideoMeta;
use crate::media::{probe, worker::ProcessJob};
use sqlx::SqlitePool;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::fs;
use tokio::sync::{broadcast, mpsc};
use tokio::time::{sleep, Duration};
use uuid::Uuid;

const VIDEO_EXTENSIONS: &[&str] = &[".mp4", ".mov", ".avi", ".mkv", ".webm", ".ts"];

/// Jeda antara dua sampel metadata untuk uji stabilitas.
const STABILITY_DELAY: Duration = Duration::from_millis(1500);
/// Jumlah percobaan probe + gate codec sebelum file dikarantina.
const PROCESS_ATTEMPTS: u32 = 3;
/// Backoff dasar antar percobaan (dikali nomor percobaan).
const RETRY_BACKOFF_MS: u64 = 400;

pub fn spawn_inbox_watcher(
    pool: SqlitePool,
    config: Arc<Config>,
    sse_tx: broadcast::Sender<String>,
    worker_tx: mpsc::Sender<ProcessJob>,
) {
    tokio::spawn(async move {
        let inbox_path = format!("{}/webdav-inbox", config.storage_path);
        let staging_dir = format!("{}/staging", config.storage_path);
        let _ = fs::create_dir_all(&inbox_path).await;
        let _ = fs::create_dir_all(&staging_dir).await;

        tracing::info!("WebDAV inbox watcher started at {}", inbox_path);

        loop {
            sleep(Duration::from_secs(3)).await;
            gc_orphan_uploading(&inbox_path).await;
            if let Ok(entries) = scan_inbox_recursive(&inbox_path).await {
                for file_path in entries {
                    if let Err(e) =
                        process_inbox_file(&pool, &config, &sse_tx, &worker_tx, &file_path).await
                    {
                        tracing::error!("Error processing inbox file {:?}: {}", file_path, e);
                    }
                }
            }
        }
    });
}

fn is_video_file(path: &Path) -> bool {
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        let dot_ext = format!(".{}", ext.to_lowercase());
        VIDEO_EXTENSIONS.contains(&dot_ext.as_str())
    } else {
        false
    }
}

/// Ekstensi asli nama file masuk (bukan dipaksa .mp4) supaya file original
/// yang diunduh balik tetap berekstensi benar.
fn original_extension(path: &Path) -> String {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .filter(|e| !e.is_empty() && e.len() <= 5 && e.chars().all(|c| c.is_ascii_alphanumeric()))
        .unwrap_or_else(|| "mp4".to_string())
}

async fn gc_orphan_uploading(root: &str) {
    let mut dirs_to_visit = vec![PathBuf::from(root)];
    while let Some(current_dir) = dirs_to_visit.pop() {
        if let Ok(mut read_dir) = fs::read_dir(&current_dir).await {
            while let Ok(Some(entry)) = read_dir.next_entry().await {
                let file_name = entry.file_name().to_string_lossy().to_string();
                let path = entry.path();
                if let Ok(meta) = entry.metadata().await {
                    if meta.is_dir() {
                        dirs_to_visit.push(path);
                    } else if meta.is_file()
                        && file_name.starts_with('.')
                        && file_name.ends_with(".uploading")
                    {
                        if let Ok(modified) = meta.modified() {
                            if let Ok(elapsed) = modified.elapsed() {
                                if elapsed.as_secs() > 86400 && fs::remove_file(&path).await.is_ok()
                                {
                                    tracing::info!(
                                        "Removed orphaned .uploading file: {}",
                                        path.display()
                                    );
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

async fn scan_inbox_recursive(root: &str) -> Result<Vec<PathBuf>, std::io::Error> {
    let mut results = Vec::new();
    let mut dirs_to_visit = vec![PathBuf::from(root)];

    while let Some(current_dir) = dirs_to_visit.pop() {
        if let Ok(mut read_dir) = fs::read_dir(&current_dir).await {
            while let Ok(Some(entry)) = read_dir.next_entry().await {
                let file_name = entry.file_name().to_string_lossy().to_string();
                if file_name.starts_with('.') || file_name.ends_with(".folderid") {
                    continue;
                }
                let path = entry.path();
                if let Ok(meta) = entry.metadata().await {
                    if meta.is_dir() {
                        dirs_to_visit.push(path);
                    } else if meta.is_file() && is_video_file(&path) {
                        results.push(path);
                    }
                }
            }
        }
    }

    Ok(results)
}

/// `(len, mtime)` — dua sampel identik berarti file sudah tidak ditulis lagi.
async fn sample_signature(path: &Path) -> Option<(u64, Option<std::time::SystemTime>)> {
    let meta = fs::metadata(path).await.ok()?;
    Some((meta.len(), meta.modified().ok()))
}

/// Pindahkan file; `rename` lintas-filesystem bisa gagal (EXDEV), jadi jatuh ke
/// copy + hapus sumber.
async fn move_with_fallback(from: &Path, to: &Path) -> std::io::Result<()> {
    match fs::rename(from, to).await {
        Ok(()) => Ok(()),
        Err(rename_err) => {
            if let Err(copy_err) = fs::copy(from, to).await {
                return Err(std::io::Error::new(
                    copy_err.kind(),
                    format!("rename failed: {}; copy failed: {}", rename_err, copy_err),
                ));
            }
            match fs::remove_file(from).await {
                Ok(()) => Ok(()),
                Err(e) => {
                    // Sumber masih ada: buang duplikat tujuan supaya tidak dobel.
                    let _ = fs::remove_file(to).await;
                    Err(e)
                }
            }
        }
    }
}

/// Probe + gate codec dengan retry singkat. File yang baru selesai ditulis
/// kadang gagal satu kali (moov belum lengkap), jadi jangan langsung dibuang.
async fn probe_with_retries(file_str: &str) -> Result<VideoMeta, String> {
    let mut last_err: Option<String> = None;
    for attempt in 1..=PROCESS_ATTEMPTS {
        match probe::probe_video(file_str).await {
            Ok(meta) => {
                let codec = meta.codec.clone().unwrap_or_else(|| "unknown".to_string());
                if probe::is_codec_allowed(&codec) {
                    return Ok(meta);
                }
                last_err = Some(format!("non-H.264 codec rejected: {}", codec));
            }
            Err(e) => last_err = Some(e),
        }
        if attempt < PROCESS_ATTEMPTS {
            sleep(Duration::from_millis(RETRY_BACKOFF_MS * attempt as u64)).await;
        }
    }
    Err(last_err.unwrap_or_else(|| "unknown probe error".to_string()))
}

/// File yang ditolak (probe/codec gagal) TIDAK dihapus: dipindah ke
/// `<storage>/webdav-inbox/.quarantine/` supaya bisa diperiksa manual.
async fn quarantine_file(config: &Config, file_path: &Path) {
    let dir = format!("{}/webdav-inbox/.quarantine", config.storage_path);
    if let Err(e) = fs::create_dir_all(&dir).await {
        tracing::error!("Cannot create quarantine dir {}: {}", dir, e);
        return;
    }

    let name = file_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("unknown");
    let dest = PathBuf::from(&dir).join(format!("{}-{}", Uuid::new_v4(), name));
    if let Err(e) = move_with_fallback(file_path, &dest).await {
        tracing::error!("Failed to quarantine {}: {}", file_path.display(), e);
        return;
    }
    tracing::warn!(
        "Inbox file quarantined: {} -> {}",
        file_path.display(),
        dest.display()
    );

    // Sidecar folder ikut dipindah supaya tidak tertinggal sebagai orphan.
    let sidecar = PathBuf::from(format!("{}.folderid", file_path.to_string_lossy()));
    if matches!(fs::try_exists(&sidecar).await, Ok(true)) {
        let sidecar_dest =
            PathBuf::from(&dir).join(format!("{}-{}.folderid", Uuid::new_v4(), name));
        if let Err(e) = move_with_fallback(&sidecar, &sidecar_dest).await {
            tracing::error!("Failed to quarantine sidecar {}: {}", sidecar.display(), e);
        }
    }
}

async fn process_inbox_file(
    pool: &SqlitePool,
    config: &Config,
    sse_tx: &broadcast::Sender<String>,
    worker_tx: &mpsc::Sender<ProcessJob>,
    file_path: &Path,
) -> Result<(), String> {
    // Stabilitas 2 sampel: (len, mtime) harus sama di dua poll berturut-turut.
    let Some(sig1) = sample_signature(file_path).await else {
        return Ok(());
    };
    let len1 = sig1.0;
    if len1 < 1024 {
        return Ok(());
    }

    sleep(STABILITY_DELAY).await;
    let Some(sig2) = sample_signature(file_path).await else {
        return Ok(());
    };
    if sig2 != sig1 {
        // Masih ditulis (ukuran/mtime bergerak) — coba lagi siklus berikutnya.
        return Ok(());
    }

    let file_str = file_path.to_string_lossy().to_string();
    tracing::info!("WebDAV inbox file stable: {}", file_str);

    let probe_meta = match probe_with_retries(&file_str).await {
        Ok(m) => m,
        Err(e) => {
            tracing::warn!(
                "Rejecting inbox file {} after {} attempts: {}",
                file_str,
                PROCESS_ATTEMPTS,
                e
            );
            quarantine_file(config, file_path).await;
            return Ok(());
        }
    };
    tracing::debug!(
        "Inbox probe ok: {} codec={:?} duration={:?}",
        file_str,
        probe_meta.codec,
        probe_meta.duration
    );

    let title = file_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("untitled");

    // vidme-webdav-dedup (05-12-26): buang file identik (title+size cocok dengan
    // video yang sudah ada) SEBELUM rename/insert — ini titik yang dulu selalu
    // meloloskan retry WebDAV sebagai baris kedua.
    match db::videos::find_duplicate_by_title_size(pool, title, len1 as i64).await {
        Ok(Some(existing)) => {
            tracing::warn!(
                "WebDAV duplicate skipped: '{}' ({} bytes) == video {}",
                title,
                len1,
                existing.id
            );
            let _ = fs::remove_file(file_path).await;
            let _ = fs::remove_file(format!("{}.folderid", file_str)).await;
            return Ok(());
        }
        Ok(None) => {}
        Err(e) => {
            tracing::warn!("Dedup check failed for {}: {}", file_str, e);
            return Ok(());
        }
    }

    let sidecar_path = format!("{}.folderid", file_str);
    let folder_id = if matches!(fs::try_exists(&sidecar_path).await, Ok(true)) {
        fs::read_to_string(&sidecar_path)
            .await
            .ok()
            .map(|c| c.trim().to_string())
            .filter(|c| !c.is_empty())
    } else {
        None
    };

    let video_id = Uuid::new_v4().to_string();
    let video_filename = format!("{}.{}", video_id, original_extension(file_path));
    let staging_path = format!("{}/staging/{}", config.storage_path, video_filename);

    // Insert dulu, baru pindah file: kalau insert gagal, file tetap di inbox dan
    // dicoba lagi siklus berikutnya (tidak ada baris video yatim di DB).
    db::videos::insert_video(
        pool,
        &video_id,
        title,
        &video_filename,
        folder_id.as_deref(),
        len1 as i64,
    )
    .await
    .map_err(|e| format!("Failed to insert video to DB: {}", e))?;

    if let Err(e) = move_with_fallback(file_path, Path::new(&staging_path)).await {
        // Rollback baris DB supaya file bisa diproses ulang tanpa duplikat.
        if let Err(del_err) = db::videos::delete_video(pool, &video_id).await {
            tracing::error!(
                "Failed to roll back video row {} after staging move failure: {}",
                video_id,
                del_err
            );
        }
        return Err(format!("Failed to move inbox file to staging: {}", e));
    }

    // Sidecar dibuang paling akhir: kalau proses di atas gagal, folder id tetap
    // tersedia untuk percobaan berikutnya.
    let _ = fs::remove_file(&sidecar_path).await;

    if let Ok(Some(video)) = db::videos::get_video(pool, &video_id).await {
        let sse_msg = serde_json::json!({
            "type": "video",
            "video": video
        });
        let _ = sse_tx.send(sse_msg.to_string());
    }

    let _ = worker_tx
        .send(ProcessJob {
            video_id,
            staging_path,
        })
        .await;

    Ok(())
}
