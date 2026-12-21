//! One-time links: a secret that is shown once and stored only as a hash.

use chrono::{DateTime, Duration, Utc};
use rand::RngCore;
use sha2::{Digest, Sha256};
use sqlx::PgPool;

use super::store::UserId;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    Setup,
}

impl Purpose {
    fn name(self) -> &'static str {
        match self {
            Purpose::Setup => "setup",
        }
    }

    pub fn lifetime(self) -> Duration {
        match self {
            Purpose::Setup => Duration::hours(24),
        }
    }
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// A random secret of 32 bytes, in hex.
pub fn new_secret() -> String {
    let mut bytes = [0u8; 32];
    rand::rngs::OsRng.fill_bytes(&mut bytes);
    hex(&bytes)
}

pub fn hash_secret(secret: &str) -> String {
    hex(&Sha256::digest(secret.as_bytes()))
}

/// Issues a link for `user` and returns its secret. Earlier unused links
/// of the same purpose for the user stop working.
pub async fn issue(
    pool: &PgPool,
    purpose: Purpose,
    user: UserId,
    created_by: Option<UserId>,
    now: DateTime<Utc>,
) -> Result<String, sqlx::Error> {
    sqlx::query(
        "UPDATE skali.one_time_links SET cancelled_at = $3
         WHERE user_id = $1 AND purpose = $2 AND used_at IS NULL AND cancelled_at IS NULL",
    )
    .bind(user)
    .bind(purpose.name())
    .bind(now)
    .execute(pool)
    .await?;
    let secret = new_secret();
    sqlx::query(
        "INSERT INTO skali.one_time_links (secret_hash, purpose, user_id, expires_at, created_at, created_by)
         VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(hash_secret(&secret))
    .bind(purpose.name())
    .bind(user)
    .bind(now + purpose.lifetime())
    .bind(now)
    .bind(created_by)
    .execute(pool)
    .await?;
    Ok(secret)
}
