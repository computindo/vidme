use std::env;

#[derive(Clone, Debug)]
pub struct Config {
    pub port: u16,
    pub storage_path: String,
    pub cors_allowed_origins: Vec<String>,
    pub admin_user: Option<String>,
    pub admin_pass: Option<String>,
    pub session_ttl_hours: i64,
    pub trust_device_days: i64,
}

impl Config {
    pub fn from_env() -> Self {
        Self {
            port: env::var("PORT")
                .ok()
                .and_then(|p| p.parse().ok())
                .unwrap_or(4100),
            storage_path: env::var("STORAGE_PATH").unwrap_or_else(|_| "/storage".to_string()),
            cors_allowed_origins: env::var("CORS_ALLOWED_ORIGINS")
                .unwrap_or_default()
                .split(',')
                .map(|origin| origin.trim().to_string())
                .filter(|origin| !origin.is_empty())
                .collect(),
            admin_user: env::var("ADMIN_USER").ok().filter(|v| !v.trim().is_empty()),
            admin_pass: env::var("ADMIN_PASS").ok().filter(|v| !v.trim().is_empty()),
            session_ttl_hours: env::var("SESSION_TTL_HOURS")
                .ok()
                .and_then(|value| value.parse().ok())
                .unwrap_or(24),
            trust_device_days: env::var("TRUST_DEVICE_DAYS")
                .ok()
                .and_then(|value| value.parse().ok())
                .unwrap_or(90),
        }
    }

    /// True when both bootstrap admin credentials are configured.
    pub fn has_bootstrap_admin(&self) -> bool {
        self.admin_user.is_some() && self.admin_pass.is_some()
    }
}
