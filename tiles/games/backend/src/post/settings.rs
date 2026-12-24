//! The stored settings of the weekend post.

use std::collections::HashSet;

use skali_module_api::serde::{Deserialize, Serialize};
use skali_module_api::sqlx::{self, PgPool};

use super::rows::normalized;

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Settings {
    pub home_venues: Vec<String>,
}

/// The saved settings, or the defaults while none are saved.
pub async fn load(db: &PgPool) -> Result<Settings, sqlx::Error> {
    let home_venues =
        sqlx::query_scalar("SELECT home_venues FROM games.post_settings WHERE id = 1")
            .fetch_optional(db)
            .await?;
    Ok(home_venues.map_or_else(Settings::default, |home_venues| Settings { home_venues }))
}

pub async fn save(db: &PgPool, settings: &Settings) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO games.post_settings (id, home_venues) VALUES (1, $1)
         ON CONFLICT (id) DO UPDATE SET home_venues = $1, updated_at = now()",
    )
    .bind(&settings.home_venues)
    .execute(db)
    .await?;
    Ok(())
}

/// The names without spaces around them, and without blanks and repeats. A
/// repeat differs at most in case and spaces, which no venue match sees.
pub fn checked(raw: Vec<String>) -> Vec<String> {
    let mut seen = HashSet::new();
    raw.iter()
        .map(|name| name.trim())
        .filter(|name| !name.is_empty() && seen.insert(normalized(name)))
        .map(str::to_string)
        .collect()
}
