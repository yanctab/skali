//! The stored settings of the weekend post.

use std::collections::HashSet;

use skali_module_api::serde::{Deserialize, Serialize};
use skali_module_api::sqlx::{self, PgPool};

use super::names::Language;
use super::rows::normalized;
use super::template::Templates;
use super::texts;

#[derive(Debug, Serialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Settings {
    pub home_venues: Vec<String>,
    pub post_template: String,
    pub line_template: String,
    pub day_template: String,
}

impl Settings {
    /// The templates, which were checked when they were saved.
    pub fn templates(&self, language: Language) -> Result<Templates, String> {
        Templates::new(
            language,
            Some(&self.post_template),
            Some(&self.line_template),
            Some(&self.day_template),
        )
    }
}

/// What a save gives. What it leaves out stays as it is: the venues and the
/// templates are saved by forms of their own.
#[derive(Debug, Deserialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Change {
    pub home_venues: Option<Vec<String>>,
    pub post_template: Option<String>,
    pub line_template: Option<String>,
    pub day_template: Option<String>,
}

impl Change {
    /// Why a template is refused, if one is.
    pub fn refusal(&self) -> Option<&'static str> {
        let refused = |post: &Option<String>, line: &Option<String>, day: &Option<String>| {
            // Only the placeholders are looked at, so any language will do
            let language = Language::default();
            let (post, line, day) = (post.as_deref(), line.as_deref(), day.as_deref());
            Templates::new(language, post, line, day).is_err()
        };
        if refused(&self.post_template, &None, &None) {
            Some("post_placeholder_unknown")
        } else if refused(&None, &self.line_template, &None) {
            Some("line_placeholder_unknown")
        } else if refused(&None, &None, &self.day_template) {
            Some("day_placeholder_unknown")
        } else {
            None
        }
    }
}

/// A row of the table; a template is null until it is saved.
type Stored = (Vec<String>, Option<String>, Option<String>, Option<String>);

impl Settings {
    /// What is stored, with the defaults of `language` for what is not.
    fn filled((home_venues, post, line, day): Stored, language: Language) -> Settings {
        let default = texts::of(language);
        let or =
            |saved: Option<String>, default: &str| saved.unwrap_or_else(|| default.to_string());
        Settings {
            home_venues,
            post_template: or(post, default.post_template),
            line_template: or(line, default.line_template),
            day_template: or(day, default.day_template),
        }
    }
}

/// The saved settings, with the defaults of `language` for what is not saved.
pub async fn load(db: &PgPool, language: Language) -> Result<Settings, sqlx::Error> {
    let stored: Option<Stored> = sqlx::query_as(
        "SELECT home_venues, post_template, line_template, day_template
         FROM calendar.post_settings WHERE id = 1",
    )
    .fetch_optional(db)
    .await?;
    Ok(Settings::filled(stored.unwrap_or_default(), language))
}

/// Saves what `change` gives and answers the settings as stored.
pub async fn save(
    db: &PgPool,
    change: &Change,
    language: Language,
) -> Result<Settings, sqlx::Error> {
    let stored: Stored = sqlx::query_as(
        "INSERT INTO calendar.post_settings AS old
             (id, home_venues, post_template, line_template, day_template)
         VALUES (1, COALESCE($1, '{}'), $2, $3, $4)
         ON CONFLICT (id) DO UPDATE SET
             home_venues = COALESCE($1, old.home_venues),
             post_template = COALESCE($2, old.post_template),
             line_template = COALESCE($3, old.line_template),
             day_template = COALESCE($4, old.day_template),
             updated_at = now()
         RETURNING home_venues, post_template, line_template, day_template",
    )
    .bind(&change.home_venues)
    .bind(&change.post_template)
    .bind(&change.line_template)
    .bind(&change.day_template)
    .fetch_one(db)
    .await?;
    Ok(Settings::filled(stored, language))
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
