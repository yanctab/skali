//! Login sessions: the cookie holds a random id, the database only its hash.

use chrono::{DateTime, Duration, Utc};
use serde::Serialize;
use sqlx::{PgPool, Row};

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
         SELECT $1, id, $3, $3, $4, $5, $6, $7 FROM skali.users
         WHERE id = $2 AND status <> 'deleted' FOR SHARE",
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

/// A session as its owner sees it. `id` is a handle for ending the
/// session; it is not the cookie value.
#[derive(Debug, Serialize)]
pub struct SessionInfo {
    pub id: String,
    pub created_at: String,
    pub last_used_at: String,
    pub user_agent: Option<String>,
    pub ip: Option<String>,
    pub current: bool,
}

/// The live sessions of a user, newest first. `current` is the cookie
/// value of the request asking.
pub async fn list(
    pool: &PgPool,
    user: UserId,
    current: &str,
    now: DateTime<Utc>,
) -> Result<Vec<SessionInfo>, sqlx::Error> {
    let rows = sqlx::query(
        "SELECT id_hash AS id, created_at, last_used_at, user_agent, ip, id_hash = $2 AS current
         FROM skali.sessions
         WHERE user_id = $1 AND ended_at IS NULL AND expires_at > $3
         ORDER BY created_at DESC, id_hash",
    )
    .bind(user)
    .bind(hash_secret(current))
    .bind(now)
    .fetch_all(pool)
    .await?;
    rows.iter()
        .map(|row| {
            Ok(SessionInfo {
                id: row.try_get("id")?,
                created_at: row.try_get::<DateTime<Utc>, _>("created_at")?.to_rfc3339(),
                last_used_at: row
                    .try_get::<DateTime<Utc>, _>("last_used_at")?
                    .to_rfc3339(),
                user_agent: row.try_get("user_agent")?,
                ip: row.try_get("ip")?,
                current: row.try_get("current")?,
            })
        })
        .collect()
}

/// Ends one of a user's own sessions by its handle. False when the user
/// has no such live session.
pub async fn end_own(
    pool: &PgPool,
    user: UserId,
    handle: &str,
    now: DateTime<Utc>,
) -> Result<bool, sqlx::Error> {
    let done = sqlx::query(
        "UPDATE skali.sessions SET ended_at = $3
         WHERE id_hash = $1 AND user_id = $2 AND ended_at IS NULL AND expires_at > $3",
    )
    .bind(handle)
    .bind(user)
    .bind(now)
    .execute(pool)
    .await?;
    Ok(done.rows_affected() == 1)
}

/// Ends every live session of a user.
pub async fn end_all(pool: &PgPool, user: UserId, now: DateTime<Utc>) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE skali.sessions SET ended_at = $2 WHERE user_id = $1 AND ended_at IS NULL")
        .bind(user)
        .bind(now)
        .execute(pool)
        .await?;
    Ok(())
}

/// Ends every live session of a user except the one with hash `keep`.
pub async fn end_all_except(
    pool: &PgPool,
    user: UserId,
    keep: &str,
    now: DateTime<Utc>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE skali.sessions SET ended_at = $3
         WHERE user_id = $1 AND id_hash <> $2 AND ended_at IS NULL",
    )
    .bind(user)
    .bind(keep)
    .bind(now)
    .execute(pool)
    .await?;
    Ok(())
}
