use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Small in-memory fixed-window rate limiter keyed by client IP.
pub struct RateLimiter {
    inner: Mutex<HashMap<IpAddr, (Instant, u32)>>,
    window: Duration,
    max_attempts: u32,
}

impl RateLimiter {
    pub fn new(window: Duration, max_attempts: u32) -> Self {
        Self {
            inner: Mutex::new(HashMap::new()),
            window,
            max_attempts,
        }
    }

    /// Returns true when the request is allowed, false when the window is exhausted.
    pub fn check(&self, ip: IpAddr) -> bool {
        let now = Instant::now();
        let mut map = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());

        map.retain(|_, (start, _)| now.duration_since(*start) < self.window);

        let entry = map.entry(ip).or_insert((now, 0));
        if now.duration_since(entry.0) >= self.window {
            *entry = (now, 0);
        }
        entry.1 = entry.1.saturating_add(1);
        entry.1 <= self.max_attempts
    }

    /// Clears the counter for an IP (used after a successful login).
    pub fn reset(&self, ip: IpAddr) {
        let mut map = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        map.remove(&ip);
    }
}
