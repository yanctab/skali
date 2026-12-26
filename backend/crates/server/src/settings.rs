//! The general settings an admin keeps for skali: its one timezone (ADR 0030).

use serde::Serialize;
use sqlx::PgPool;

/// The zone that applies until an admin sets one.
pub const DEFAULT_TIMEZONE: &str = "Europe/Stockholm";

#[derive(Debug, Serialize)]
pub struct Settings {
    pub timezone: String,
}

pub async fn load(pool: &PgPool) -> Result<Settings, sqlx::Error> {
    Ok(Settings {
        timezone: timezone(pool).await?,
    })
}

/// The zone that applies. Failing to read it is an error, never the default.
pub async fn timezone(pool: &PgPool) -> Result<String, sqlx::Error> {
    let stored: Option<String> =
        sqlx::query_scalar("SELECT timezone FROM skali.general_settings")
            .fetch_one(pool)
            .await?;
    Ok(stored.unwrap_or_else(|| DEFAULT_TIMEZONE.to_string()))
}

pub async fn set_timezone(pool: &PgPool, name: &str) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE skali.general_settings SET timezone = $1, updated_at = now()")
        .bind(name)
        .execute(pool)
        .await?;
    Ok(())
}
