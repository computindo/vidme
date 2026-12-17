use std::sync::Arc;

use argon2::{
    password_hash::SaltString, Algorithm, Argon2, Params, PasswordHash, PasswordHasher,
    PasswordVerifier, Version,
};
use rand::RngCore;
use tokio::sync::Semaphore;

use crate::error::ApiError;

// vidme-argon2: interactive-login tuning (19 MiB, 2 passes, 1 lane).
const M_COST_KIB: u32 = 19 * 1024;
const T_COST: u32 = 2;
const P_COST: u32 = 1;

fn argon2() -> Result<Argon2<'static>, ApiError> {
    let params = Params::new(M_COST_KIB, T_COST, P_COST, None).map_err(|_| ApiError::internal())?;
    Ok(Argon2::new(Algorithm::Argon2id, Version::V0x13, params))
}

/// Argon2id hash. The CPU-bound work runs on the blocking pool and is bounded by
/// the shared semaphore (permits 3) so a burst of logins cannot starve the runtime.
pub async fn hash_password(semaphore: &Arc<Semaphore>, password: &str) -> Result<String, ApiError> {
    let password = password.to_string();
    let permit = semaphore
        .clone()
        .acquire_owned()
        .await
        .map_err(|_| ApiError::internal())?;

    tokio::task::spawn_blocking(move || -> Result<String, ApiError> {
        let _permit = permit;
        let argon = argon2()?;
        let mut salt_bytes = [0u8; 16];
        rand::thread_rng().fill_bytes(&mut salt_bytes);
        let salt = SaltString::encode_b64(&salt_bytes).map_err(|_| ApiError::internal())?;
        argon
            .hash_password(password.as_bytes(), &salt)
            .map(|hash| hash.to_string())
            .map_err(|_| ApiError::internal())
    })
    .await
    .map_err(|_| ApiError::internal())?
}

/// Verifies a password against a stored PHC string. Any malformed hash or
/// mismatch is reported as `Ok(false)` — never as a distinguishable error.
pub async fn verify_password(
    semaphore: &Arc<Semaphore>,
    password: &str,
    hash: &str,
) -> Result<bool, ApiError> {
    let password = password.to_string();
    let hash = hash.to_string();
    let permit = semaphore
        .clone()
        .acquire_owned()
        .await
        .map_err(|_| ApiError::internal())?;

    let ok = tokio::task::spawn_blocking(move || -> bool {
        let _permit = permit;
        let Ok(argon) = argon2() else { return false };
        let Ok(parsed) = PasswordHash::new(&hash) else {
            return false;
        };
        argon.verify_password(password.as_bytes(), &parsed).is_ok()
    })
    .await
    .map_err(|_| ApiError::internal())?;

    Ok(ok)
}
