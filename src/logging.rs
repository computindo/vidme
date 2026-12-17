use std::sync::OnceLock;
use std::time::{Duration, SystemTime};
use tracing_appender::non_blocking::WorkerGuard;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

static LOG_GUARD: OnceLock<WorkerGuard> = OnceLock::new();

/// Retensi file log harian: `app.log.*` lebih tua dari ini dihapus.
const LOG_RETENTION_DAYS: u64 = 14;
/// Interval sapu bersih log lama.
const LOG_CLEANUP_INTERVAL: Duration = Duration::from_secs(24 * 60 * 60);

/// Initialise tracing with a file appender under `<storage_path>/logs`.
/// The writer guard is kept alive for the lifetime of the process.
pub fn init(storage_path: &str) {
    let log_dir = format!("{}/logs", storage_path);
    let _ = std::fs::create_dir_all(&log_dir);

    let file_appender = tracing_appender::rolling::daily(&log_dir, "app.log");
    let (non_blocking, guard) = tracing_appender::non_blocking(file_appender);
    let _ = LOG_GUARD.set(guard);

    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "vidme_backend=info,tower_http=info".into()),
        )
        .with(tracing_subscriber::fmt::layer().with_ansi(true))
        .with(
            tracing_subscriber::fmt::layer()
                .with_ansi(false)
                .with_writer(non_blocking),
        )
        .init();

    spawn_log_retention(log_dir);
}

/// Sapu log lama di background; kalau `init` dipanggil di luar runtime tokio,
/// cleanup dilewati (bukan alasan gagal start).
fn spawn_log_retention(log_dir: String) {
    let Ok(handle) = tokio::runtime::Handle::try_current() else {
        return;
    };
    handle.spawn(async move {
        loop {
            cleanup_old_logs(&log_dir).await;
            tokio::time::sleep(LOG_CLEANUP_INTERVAL).await;
        }
    });
}

async fn cleanup_old_logs(log_dir: &str) {
    let Ok(mut entries) = tokio::fs::read_dir(log_dir).await else {
        return;
    };
    let Some(cutoff) =
        SystemTime::now().checked_sub(Duration::from_secs(LOG_RETENTION_DAYS * 24 * 60 * 60))
    else {
        return;
    };

    loop {
        let entry = match entries.next_entry().await {
            Ok(Some(entry)) => entry,
            Ok(None) => break,
            Err(e) => {
                tracing::warn!("Log retention: read_dir failed in {}: {}", log_dir, e);
                break;
            }
        };

        // Hanya file rotasi harian (app.log.YYYY-MM-DD); app.log aktif tidak disentuh.
        let name = entry.file_name().to_string_lossy().to_string();
        if !name.starts_with("app.log.") {
            continue;
        }
        let Ok(meta) = entry.metadata().await else {
            continue;
        };
        let Ok(modified) = meta.modified() else {
            continue;
        };
        if modified < cutoff {
            if let Err(e) = tokio::fs::remove_file(entry.path()).await {
                tracing::warn!("Log retention: cannot remove {}: {}", name, e);
            }
        }
    }
}
