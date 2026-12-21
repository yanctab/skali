//! Login sessions: the cookie holds a random id, the database only its hash.

use chrono::{DateTime, Duration, Utc};
use sqlx::PgPool;

use super::links::{hash_secret, new_secret};
use super::store::UserId;

pub const COOKIE: &str = "skali_session";

/// How long a session lives when the user asked to stay logged in.
pub const STAY_LOGGED_IN: Duration = Duration::days(30);

fn lifetime(stay_logged_in: bool) -> Duration {
    if stay_logged_in {
        STAY_LOGGED_IN
    } else {
        Duration::hours(12)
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

/// Whose session the cookie value is, if it is a live one. A use of the
/// session is recorded.
pub async fn resolve(
    pool: &PgPool,
    cookie: &str,
    now: DateTime<Utc>,
) -> Result<Option<UserId>, sqlx::Error> {
    sqlx::query_scalar(
        "UPDATE skali.sessions SET last_used_at = $2
         WHERE id_hash = $1 AND ended_at IS NULL AND expires_at > $2
         RETURNING user_id",
    )
    .bind(hash_secret(cookie))
    .bind(now)
    .fetch_optional(pool)
    .await
}

/// Ends the session the cookie value belongs to.
pub async fn end(pool: &PgPool, cookie: &str, now: DateTime<Utc>) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE skali.sessions SET ended_at = $2 WHERE id_hash = $1 AND ended_at IS NULL")
        .bind(hash_secret(cookie))
        .bind(now)
        .execute(pool)
        .await?;
    Ok(())
}
