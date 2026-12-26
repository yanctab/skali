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
    Ok(applied(stored))
}

/// The zone that applies for what is stored. A name the tz database no longer
/// has reads as the default, and is logged.
fn applied(stored: Option<String>) -> String {
    let Some(stored) = stored else {
        return DEFAULT_TIMEZONE.to_string();
    };
    let zone = known(&stored).unwrap_or_else(|| {
        tracing::error!(
            %stored,
            "the stored timezone is not in the tz database; {DEFAULT_TIMEZONE} applies"
        );
        DEFAULT_TIMEZONE
    });
    zone.to_string()
}

/// The tz database's name for `name`, if it has it. The one place skali uses
/// a timezone library.
fn known(name: &str) -> Option<&'static str> {
    name.parse::<chrono_tz::Tz>().ok().map(|zone| zone.name())
}

#[derive(Debug)]
pub enum SetError {
    TimezoneUnknown,
    Database(sqlx::Error),
}

impl From<sqlx::Error> for SetError {
    fn from(error: sqlx::Error) -> Self {
        SetError::Database(error)
    }
}

pub async fn set_timezone(pool: &PgPool, name: &str) -> Result<(), SetError> {
    let name = known(name).ok_or(SetError::TimezoneUnknown)?;
    sqlx::query("UPDATE skali.general_settings SET timezone = $1, updated_at = now()")
        .bind(name)
        .execute(pool)
        .await?;
    Ok(())
}
