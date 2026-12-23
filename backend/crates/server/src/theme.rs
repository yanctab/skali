//! The theme: the colours and logo an admin gives the panel (ADR 0017 §4). Only
//! what the admin chose is stored; the frontend has the defaults and derives the
//! text colours and the glow from what it is served.

use std::net::IpAddr;

use serde::{Deserialize, Serialize};
use sqlx::PgPool;

use crate::auth::audit::{self, Actor};
use crate::auth::store::UserId;
use crate::images::{self, ImageKind};

/// The stored colours, each `#rrggbb`, and the address of the uploaded logo;
/// `None` is skali's default.
#[derive(Debug, Serialize)]
pub struct Theme {
    pub hero: Option<String>,
    pub accent: Option<String>,
    pub primary: Option<String>,
    pub secondary: Option<String>,
    pub page: Option<String>,
    pub logo: Option<String>,
    /// The address of the uploaded background image.
    pub background_image: Option<String>,
    pub background: Background,
}

/// What is behind the panel.
#[derive(Debug, Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Background {
    Plain,
    Image,
}

impl Background {
    /// As the database has it.
    fn name(self) -> &'static str {
        match self {
            Background::Plain => "plain",
            Background::Image => "image",
        }
    }
}

/// What is left out stays as it is.
#[derive(Debug, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ThemeChange {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hero: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub accent: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub primary: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub secondary: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub background: Option<Background>,
}

pub async fn load(pool: &PgPool) -> Result<Theme, sqlx::Error> {
    let (hero, accent, primary, secondary, page, background): (_, _, _, _, _, String) =
        sqlx::query_as(
            "SELECT hero, accent, primary_colour, secondary, page, background_kind
             FROM skali.theme",
        )
        .fetch_one(pool)
        .await?;
    Ok(Theme {
        hero,
        accent,
        primary,
        secondary,
        page,
        logo: images::url(pool, ImageKind::Logo).await?,
        background_image: images::url(pool, ImageKind::Background).await?,
        background: if background == Background::Image.name() {
            Background::Image
        } else {
            Background::Plain
        },
    })
}

/// One of the theme's colours.
#[derive(Debug, Clone, Copy)]
pub enum Part {
    Hero,
    Accent,
    Primary,
    Secondary,
    Page,
}

#[derive(Debug)]
pub enum ThemeError {
    InvalidColour(Part),
    /// The text on the colour would be below [`MIN_CONTRAST`].
    LowContrast(Part),
    /// The accent as text on the hero would be below [`MIN_CONTRAST`].
    AccentOnHero,
    /// An image background while no background image is stored.
    NoBackgroundImage,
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

/// The text colour of the page, which `page` is the background of, see `theme.ts`.
const PAGE_TEXT: &str = "#1c2430";

/// skali's default hero and accent, see `theme.ts`.
const DEFAULT_HERO: &str = "#10344e";
const DEFAULT_ACCENT: &str = "#ff9f6e";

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

fn is_readable(part: Part, colour: &str) -> bool {
    let texts: &[&str] = match part {
        Part::Page => &[PAGE_TEXT],
        _ => &TEXT_COLOURS,
    };
    texts
        .iter()
        .any(|text| contrast(colour, text) >= MIN_CONTRAST)
}

/// The colour as it is stored, or why it is refused.
fn check(part: Part, colour: &str) -> Result<String, ThemeError> {
    let colour = parse_hex(colour).ok_or(ThemeError::InvalidColour(part))?;
    if !is_readable(part, &colour) {
        return Err(ThemeError::LowContrast(part));
    }
    Ok(colour)
}

/// The accent is also text on the hero. Whichever of the two is not given is the
/// stored one, or else skali's default. A change of neither is not checked.
async fn check_accent_on_hero(
    pool: &PgPool,
    hero: Option<&str>,
    accent: Option<&str>,
) -> Result<(), ThemeError> {
    if hero.is_none() && accent.is_none() {
        return Ok(());
    }
    let stored: (Option<String>, Option<String>) =
        sqlx::query_as("SELECT hero, accent FROM skali.theme")
            .fetch_one(pool)
            .await?;
    let hero = hero.or(stored.0.as_deref()).unwrap_or(DEFAULT_HERO);
    let accent = accent.or(stored.1.as_deref()).unwrap_or(DEFAULT_ACCENT);
    if contrast(accent, hero) < MIN_CONTRAST {
        return Err(ThemeError::AccentOnHero);
    }
    Ok(())
}

/// Everything is checked before anything is saved.
pub async fn change(
    pool: &PgPool,
    actor: UserId,
    change: &ThemeChange,
    ip: Option<IpAddr>,
) -> Result<(), ThemeError> {
    let colour = |part, given: &Option<String>| {
        given
            .as_deref()
            .map(|colour| check(part, colour))
            .transpose()
    };
    let checked = ThemeChange {
        hero: colour(Part::Hero, &change.hero)?,
        accent: colour(Part::Accent, &change.accent)?,
        primary: colour(Part::Primary, &change.primary)?,
        secondary: colour(Part::Secondary, &change.secondary)?,
        page: colour(Part::Page, &change.page)?,
        background: change.background,
    };
    check_accent_on_hero(pool, checked.hero.as_deref(), checked.accent.as_deref()).await?;
    if matches!(change.background, Some(Background::Image))
        && images::url(pool, ImageKind::Background).await?.is_none()
    {
        return Err(ThemeError::NoBackgroundImage);
    }
    sqlx::query(
        "UPDATE skali.theme SET hero = COALESCE($1, hero), accent = COALESCE($2, accent),
             primary_colour = COALESCE($3, primary_colour),
             secondary = COALESCE($4, secondary), page = COALESCE($5, page)",
    )
    .bind(&checked.hero)
    .bind(&checked.accent)
    .bind(&checked.primary)
    .bind(&checked.secondary)
    .bind(&checked.page)
    .execute(pool)
    .await?;
    let colours = ThemeChange {
        background: None,
        ..checked
    };
    let details = serde_json::json!(colours);
    if details != serde_json::json!({}) {
        let action = "theme.colours_set";
        audit::record(pool, Actor::User(actor), action, None, details, ip).await?;
    }
    if let Some(kind) = change.background {
        set_background_kind(pool, actor, kind, ip).await?;
    }
    Ok(())
}

/// Nothing is recorded when the background already was of that kind.
async fn set_background_kind(
    pool: &PgPool,
    actor: UserId,
    kind: Background,
    ip: Option<IpAddr>,
) -> Result<(), sqlx::Error> {
    let changed =
        sqlx::query("UPDATE skali.theme SET background_kind = $1 WHERE background_kind <> $1")
            .bind(kind.name())
            .execute(pool)
            .await?;
    if changed.rows_affected() > 0 {
        let details = serde_json::json!({ "background": kind });
        let action = "theme.background_kind_set";
        audit::record(pool, Actor::User(actor), action, None, details, ip).await?;
    }
    Ok(())
}

/// Takes the background image away, which leaves the background plain.
pub async fn remove_background(
    pool: &PgPool,
    actor: UserId,
    ip: Option<IpAddr>,
) -> Result<(), sqlx::Error> {
    set_background_kind(pool, actor, Background::Plain, ip).await?;
    images::remove(pool, ImageKind::Background, actor, ip).await
}

/// Back to skali's defaults.
pub async fn reset(pool: &PgPool, actor: UserId, ip: Option<IpAddr>) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE skali.theme SET hero = NULL, accent = NULL, primary_colour = NULL,
             secondary = NULL, page = NULL",
    )
    .execute(pool)
    .await?;
    images::remove(pool, ImageKind::Logo, actor, ip).await?;
    remove_background(pool, actor, ip).await?;
    let details = serde_json::json!({});
    audit::record(pool, Actor::User(actor), "theme.reset", None, details, ip).await
}
