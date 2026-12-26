//! The general settings an admin keeps for skali: its one timezone (ADR 0030).

use std::net::IpAddr;

use serde::Serialize;
use sqlx::PgPool;

use crate::auth::audit::{self, Actor};
use crate::auth::store::UserId;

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

/// A name that is refused stores nothing. The change and its audit entry are
/// written together.
pub async fn set_timezone(
    pool: &PgPool,
    actor: UserId,
    name: &str,
    ip: Option<IpAddr>,
) -> Result<(), SetError> {
    let to = known(name).ok_or(SetError::TimezoneUnknown)?;
    let mut tx = pool.begin().await?;
    // Locked, so that a change made at the same time cannot make `from` wrong
    let stored: Option<String> =
        sqlx::query_scalar("SELECT timezone FROM skali.general_settings FOR UPDATE")
            .fetch_one(&mut *tx)
            .await?;
    let from = applied(stored);
    sqlx::query("UPDATE skali.general_settings SET timezone = $1, updated_at = now()")
        .bind(to)
        .execute(&mut *tx)
        .await?;
    let details = serde_json::json!({ "from": from, "to": to });
    let action = "settings.timezone_set";
    audit::record(&mut *tx, Actor::User(actor), action, None, details, ip).await?;
    tx.commit().await?;
    Ok(())
}
