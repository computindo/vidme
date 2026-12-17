use crate::auth::rate_limit::RateLimiter;
use crate::config::Config;
use crate::media::suggestions::SuggestionsManager;
use crate::media::worker::ProcessJob;
use sqlx::SqlitePool;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{broadcast, mpsc, Semaphore};

#[derive(Clone)]
pub struct AppState {
    pub pool: SqlitePool,
    pub config: Arc<Config>,
    pub sse_tx: broadcast::Sender<String>,
    pub worker_tx: mpsc::Sender<ProcessJob>,
    pub suggestions: Arc<SuggestionsManager>,
    /// Bounds concurrent Argon2id hashing work.
    pub argon_semaphore: Arc<Semaphore>,
    /// Fixed-window limiter for login attempts.
    pub login_limiter: Arc<RateLimiter>,
    /// Fixed-window limiter for bulk downloads.
    pub bulk_download_limiter: Arc<RateLimiter>,
}

impl AppState {
    pub fn new(
        pool: SqlitePool,
        config: Config,
        worker_tx: mpsc::Sender<ProcessJob>,
    ) -> (Self, broadcast::Receiver<String>) {
        let (sse_tx, sse_rx) = broadcast::channel(200);
        let suggestions = Arc::new(SuggestionsManager::new(Path::new(&config.storage_path)));
        let state = Self {
            pool,
            config: Arc::new(config),
            sse_tx,
            worker_tx,
            suggestions,
            argon_semaphore: Arc::new(Semaphore::new(3)),
            login_limiter: Arc::new(RateLimiter::new(Duration::from_secs(15 * 60), 10)),
            bulk_download_limiter: Arc::new(RateLimiter::new(Duration::from_secs(60), 30)),
        };
        (state, sse_rx)
    }
}
