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
    /// The text on the colour would be below [`MIN_CONTRAST`].
    LowContrast(Part),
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

/// The least contrast between a colour and the text on it (WCAG AA).
const MIN_CONTRAST: f64 = 4.5;

/// The two text colours the frontend picks between, see `themeVars.ts`.
const TEXT_COLOURS: [&str; 2] = ["#ffffff", "#1d130d"];

/// The relative luminance of a `#rrggbb` colour, as WCAG defines it.
fn luminance(colour: &str) -> f64 {
    let channel = |from: usize| {
        let value = f64::from(u8::from_str_radix(&colour[from..from + 2], 16).unwrap_or(0)) / 255.0;
        if value <= 0.04045 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * channel(1) + 0.7152 * channel(3) + 0.0722 * channel(5)
}

fn contrast(a: &str, b: &str) -> f64 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

fn is_readable(colour: &str) -> bool {
    TEXT_COLOURS
        .iter()
        .any(|text| contrast(colour, text) >= MIN_CONTRAST)
}

/// The colour as it is stored, or why it is refused.
fn check(part: Part, colour: &str) -> Result<String, ThemeError> {
    let colour = parse_hex(colour).ok_or(ThemeError::InvalidColour(part))?;
    if !is_readable(&colour) {
        return Err(ThemeError::LowContrast(part));
    }
    Ok(colour)
}

/// Every colour is checked before any is saved.
pub async fn change(pool: &PgPool, change: &ThemeChange) -> Result<(), ThemeError> {
    let checked = |part, given: &Option<String>| {
        given
            .as_deref()
            .map(|colour| check(part, colour))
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

/// Back to skali's defaults.
pub async fn reset(pool: &PgPool) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE skali.theme SET hero = NULL, accent = NULL, primary_colour = NULL")
        .execute(pool)
        .await?;
    Ok(())
}
