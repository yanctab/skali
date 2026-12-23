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

/// One of the theme's colours.
#[derive(Debug, Clone, Copy)]
pub enum Part {
    Hero,
    Accent,
    Primary,
}

#[derive(Debug)]
pub enum ThemeError {
    InvalidColour(Part),
    Database(sqlx::Error),
}

impl From<sqlx::Error> for ThemeError {
    fn from(error: sqlx::Error) -> Self {
        ThemeError::Database(error)
    }
}

/// The colour in lower case, if it is `#rrggbb`.
fn parse_hex(colour: &str) -> Option<String> {
    let digits = colour.strip_prefix('#')?;
    (digits.len() == 6 && digits.bytes().all(|b| b.is_ascii_hexdigit()))
        .then(|| colour.to_ascii_lowercase())
}

/// Every colour is checked before any is saved.
pub async fn change(pool: &PgPool, change: &ThemeChange) -> Result<(), ThemeError> {
    let checked = |part, given: &Option<String>| {
        given
            .as_deref()
            .map(|colour| parse_hex(colour).ok_or(ThemeError::InvalidColour(part)))
            .transpose()
    };
    let hero = checked(Part::Hero, &change.hero)?;
    let accent = checked(Part::Accent, &change.accent)?;
    let primary = checked(Part::Primary, &change.primary)?;
    sqlx::query(
        "UPDATE skali.theme SET hero = COALESCE($1, hero), accent = COALESCE($2, accent),
             primary_colour = COALESCE($3, primary_colour)",
    )
    .bind(hero)
    .bind(accent)
    .bind(primary)
    .execute(pool)
    .await?;
    Ok(())
}
