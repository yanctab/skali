//! The stored settings of the weekend post.

use std::collections::HashSet;

use skali_module_api::serde::{Deserialize, Serialize};
use skali_module_api::sqlx::{self, PgPool};

use super::rows::normalized;
use super::template::{self, Templates};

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
    pub fn templates(&self) -> Result<Templates, String> {
        Templates::new(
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
            Templates::new(post.as_deref(), line.as_deref(), day.as_deref()).is_err()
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

impl From<Stored> for Settings {
    fn from((home_venues, post, line, day): Stored) -> Settings {
        let or =
            |saved: Option<String>, default: &str| saved.unwrap_or_else(|| default.to_string());
        Settings {
            home_venues,
            post_template: or(post, template::POST),
            line_template: or(line, template::LINE),
            day_template: or(day, template::DAY),
        }
    }
}

/// The saved settings, with the defaults for what is not saved.
pub async fn load(db: &PgPool) -> Result<Settings, sqlx::Error> {
    let stored: Option<Stored> = sqlx::query_as(
        "SELECT home_venues, post_template, line_template, day_template
         FROM calendar.post_settings WHERE id = 1",
    )
    .fetch_optional(db)
    .await?;
    Ok(stored.unwrap_or_default().into())
}

/// Saves what `change` gives and answers the settings as stored.
pub async fn save(db: &PgPool, change: &Change) -> Result<Settings, sqlx::Error> {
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
    Ok(stored.into())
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
