use crate::config::Config;
use crate::media::suggestions::SuggestionsManager;
use crate::media::worker::ProcessJob;
use sqlx::SqlitePool;
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;
use tokio::sync::{broadcast, mpsc, Mutex};

#[derive(Clone)]
pub struct AppState {
    pub pool: SqlitePool,
    pub config: Arc<Config>,
    pub sse_tx: broadcast::Sender<String>,
    pub worker_tx: mpsc::Sender<ProcessJob>,
    pub in_flight_uploads: Arc<Mutex<HashMap<String, (String, Instant)>>> ,
    pub suggestions: Arc<SuggestionsManager>,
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
            in_flight_uploads: Arc::new(Mutex::new(HashMap::new())),
            suggestions,
        };
        (state, sse_rx)
    }
}
