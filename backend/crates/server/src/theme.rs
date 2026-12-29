//! The theme: the colours and logo an admin gives the panel (ADR 0017 §4). Only
//! what the admin chose is stored; the frontend has the defaults and derives the
//! text colours and the glow from what it is served.

use std::net::IpAddr;

use serde::{Deserialize, Deserializer, Serialize};
use sqlx::types::Json;
use sqlx::{PgPool, Postgres, Transaction};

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

/// The five colours as they are stored; `None` is skali's default.
#[derive(Debug, Default, PartialEq, Deserialize, Serialize)]
struct Colours {
    hero: Option<String>,
    accent: Option<String>,
    primary: Option<String>,
    secondary: Option<String>,
    page: Option<String>,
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

/// What is left out stays as it is. A colour given as `null` is skali's default.
#[derive(Debug, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ThemeChange {
    #[serde(default, deserialize_with = "given")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hero: Option<Option<String>>,
    #[serde(default, deserialize_with = "given")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub accent: Option<Option<String>>,
    #[serde(default, deserialize_with = "given")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub primary: Option<Option<String>>,
    #[serde(default, deserialize_with = "given")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub secondary: Option<Option<String>>,
    #[serde(default, deserialize_with = "given")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page: Option<Option<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub background: Option<Background>,
}

/// Tells a colour given as `null` from one that is left out.
fn given<'de, D: Deserializer<'de>>(colour: D) -> Result<Option<Option<String>>, D::Error> {
    Option::deserialize(colour).map(Some)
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
    /// The colours have not changed yet, so there are none to bring back.
    NothingToUndo,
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

/// The accent is also text on the hero. Whichever of the two is left out is the
/// stored one, or else skali's default, which is also what `Some(None)` asks
/// for. A change of neither is not checked.
async fn check_accent_on_hero(
    pool: &PgPool,
    hero: Option<Option<&str>>,
    accent: Option<Option<&str>>,
) -> Result<(), ThemeError> {
    if hero.is_none() && accent.is_none() {
        return Ok(());
    }
    let stored: (Option<String>, Option<String>) =
        sqlx::query_as("SELECT hero, accent FROM skali.theme")
            .fetch_one(pool)
            .await?;
    let hero = hero.unwrap_or(stored.0.as_deref()).unwrap_or(DEFAULT_HERO);
    let accent = accent
        .unwrap_or(stored.1.as_deref())
        .unwrap_or(DEFAULT_ACCENT);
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
    let colour = |part, given: &Option<Option<String>>| match given {
        Some(Some(colour)) => check(part, colour).map(|colour| Some(Some(colour))),
        // skali's default needs no check of its own
        other => Ok(other.clone()),
    };
    let checked = ThemeChange {
        hero: colour(Part::Hero, &change.hero)?,
        accent: colour(Part::Accent, &change.accent)?,
        primary: colour(Part::Primary, &change.primary)?,
        secondary: colour(Part::Secondary, &change.secondary)?,
        page: colour(Part::Page, &change.page)?,
        background: change.background,
    };
    let hero = checked.hero.as_ref().map(Option::as_deref);
    let accent = checked.accent.as_ref().map(Option::as_deref);
    check_accent_on_hero(pool, hero, accent).await?;
    if matches!(change.background, Some(Background::Image))
        && images::url(pool, ImageKind::Background).await?.is_none()
    {
        return Err(ThemeError::NoBackgroundImage);
    }
    let colours = ThemeChange {
        background: None,
        ..checked
    };
    let mut details = serde_json::json!(colours);
    if details != serde_json::json!({}) {
        let (mut tx, before, _) = lock(pool).await?;
        let after = Colours {
            hero: colours.hero.unwrap_or_else(|| before.hero.clone()),
            accent: colours.accent.unwrap_or_else(|| before.accent.clone()),
            primary: colours.primary.unwrap_or_else(|| before.primary.clone()),
            secondary: colours
                .secondary
                .unwrap_or_else(|| before.secondary.clone()),
            page: colours.page.unwrap_or_else(|| before.page.clone()),
        };
        store(&mut tx, &before, &after).await?;
        // A change that leaves no colour of one's own is a reset, and is
        // recorded as `reset` records it.
        let action = if after == Colours::default() {
            details = serde_json::json!({});
            "theme.reset"
        } else {
            "theme.colours_set"
        };
        details["before"] = serde_json::json!(before);
        audit::record(&mut *tx, Actor::User(actor), action, None, details, ip).await?;
        tx.commit().await?;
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

/// The colours back to skali's defaults. The logo and the background stay.
pub async fn reset(pool: &PgPool, actor: UserId, ip: Option<IpAddr>) -> Result<(), sqlx::Error> {
    let (mut tx, before, _) = lock(pool).await?;
    store(&mut tx, &before, &Colours::default()).await?;
    let details = serde_json::json!({ "before": before });
    audit::record(
        &mut *tx,
        Actor::User(actor),
        "theme.reset",
        None,
        details,
        ip,
    )
    .await?;
    tx.commit().await
}

/// Whether [`undo`] has colours to bring back.
pub async fn can_undo(pool: &PgPool) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar("SELECT previous_colours IS NOT NULL FROM skali.theme")
        .fetch_one(pool)
        .await
}

/// Brings back the colours from before the last change of them, which is a
/// change too: a second undo brings back what the first one took away.
pub async fn undo(pool: &PgPool, actor: UserId, ip: Option<IpAddr>) -> Result<(), ThemeError> {
    let (mut tx, before, previous) = lock(pool).await?;
    let previous = previous.ok_or(ThemeError::NothingToUndo)?;
    store(&mut tx, &before, &previous).await?;
    let details = serde_json::json!({ "before": before });
    let action = "theme.colours_restored";
    audit::record(&mut *tx, Actor::User(actor), action, None, details, ip).await?;
    tx.commit().await?;
    Ok(())
}

/// The stored colours and those from before them, held against other changes
/// until the transaction ends.
async fn lock(
    pool: &PgPool,
) -> Result<(Transaction<'_, Postgres>, Colours, Option<Colours>), sqlx::Error> {
    let mut tx = pool.begin().await?;
    let (stored, previous): (Json<Colours>, Option<Json<Colours>>) = sqlx::query_as(
        "SELECT jsonb_build_object('hero', hero, 'accent', accent, 'primary', primary_colour,
             'secondary', secondary, 'page', page), previous_colours
         FROM skali.theme FOR UPDATE",
    )
    .fetch_one(&mut *tx)
    .await?;
    Ok((tx, stored.0, previous.map(|colours| colours.0)))
}

/// Stores `after`, and keeps `before` for [`undo`] if the two differ.
async fn store(
    tx: &mut Transaction<'_, Postgres>,
    before: &Colours,
    after: &Colours,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE skali.theme SET hero = $1, accent = $2, primary_colour = $3, secondary = $4,
             page = $5, previous_colours = COALESCE($6, previous_colours)",
    )
    .bind(&after.hero)
    .bind(&after.accent)
    .bind(&after.primary)
    .bind(&after.secondary)
    .bind(&after.page)
    .bind((before != after).then_some(Json(before)))
    .execute(&mut **tx)
    .await?;
    Ok(())
}
