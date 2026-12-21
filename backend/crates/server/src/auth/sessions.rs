//! Login sessions: the cookie holds a random id, the database only its hash.

use chrono::{DateTime, Duration, Utc};
use sqlx::PgPool;

use super::links::{hash_secret, new_secret};
use super::store::UserId;

pub const COOKIE: &str = "skali_session";

fn lifetime(stay_logged_in: bool) -> Duration {
    if stay_logged_in {
        Duration::days(30)
    } else {
        Duration::days(1)
    }
}

/// Starts a session and returns its id, which goes in the cookie.
pub async fn create(
    pool: &PgPool,
    user: UserId,
    stay_logged_in: bool,
    user_agent: Option<&str>,
    ip: Option<&str>,
    now: DateTime<Utc>,
) -> Result<String, sqlx::Error> {
    let id = new_secret();
    sqlx::query(
        "INSERT INTO skali.sessions
            (id_hash, user_id, created_at, last_used_at, expires_at, stay_logged_in, user_agent, ip)
         VALUES ($1, $2, $3, $3, $4, $5, $6, $7)",
    )
    .bind(hash_secret(&id))
    .bind(user)
    .bind(now)
    .bind(now + lifetime(stay_logged_in))
    .bind(stay_logged_in)
    .bind(user_agent)
    .bind(ip)
    .execute(pool)
    .await?;
    Ok(id)
}
