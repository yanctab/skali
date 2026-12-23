//! The theme: the colours an admin gives the panel (ADR 0017 §4). Only what
//! the admin chose is stored; the frontend has the defaults and derives the
//! text colours and the glow from what it is served.

use serde::{Deserialize, Serialize};
use sqlx::PgPool;

/// The stored colours, each `#rrggbb`; `None` is skali's default.
#[derive(Debug, Serialize)]
pub struct Theme {
    pub hero: Option<String>,
    pub accent: Option<String>,
    pub primary: Option<String>,
}

/// What is left out stays as it is.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ThemeChange {
    pub hero: Option<String>,
    pub accent: Option<String>,
    pub primary: Option<String>,
}

pub async fn load(pool: &PgPool) -> Result<Theme, sqlx::Error> {
    let (hero, accent, primary) =
        sqlx::query_as("SELECT hero, accent, primary_colour FROM skali.theme")
            .fetch_one(pool)
            .await?;
    Ok(Theme {
        hero,
        accent,
        primary,
    })
}

pub async fn change(pool: &PgPool, change: &ThemeChange) -> Result<(), sqlx::Error> {
    let lower = |colour: &Option<String>| colour.as_deref().map(str::to_ascii_lowercase);
    sqlx::query(
        "UPDATE skali.theme SET hero = COALESCE($1, hero), accent = COALESCE($2, accent),
             primary_colour = COALESCE($3, primary_colour)",
    )
    .bind(lower(&change.hero))
    .bind(lower(&change.accent))
    .bind(lower(&change.primary))
    .execute(pool)
    .await?;
    Ok(())
}
