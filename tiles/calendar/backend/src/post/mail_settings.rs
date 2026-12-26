//! The stored settings of the weekly mail of the weekend post.

use skali_module_api::serde::{Deserialize, Serialize};
use skali_module_api::sqlx::{self, PgPool};

use super::template;

/// Sunday, as the weekdays are numbered: 1 is Monday.
const SUNDAY: i16 = 7;
const SUBJECT: &str = "Hemmamatcher helgen {datum}";

#[derive(Debug, Serialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct MailSettings {
    pub enabled: bool,
    pub weekday: i16,
    pub subject_template: String,
}

impl Default for MailSettings {
    fn default() -> Self {
        MailSettings {
            enabled: false,
            weekday: SUNDAY,
            subject_template: SUBJECT.to_string(),
        }
    }
}

/// What a save gives. What it leaves out stays as it is.
#[derive(Debug, Deserialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct MailChange {
    pub enabled: Option<bool>,
    pub weekday: Option<i16>,
    pub subject_template: Option<String>,
}

impl MailChange {
    /// Why the change is refused, if it is.
    pub fn refusal(&self) -> Option<&'static str> {
        if self.weekday.is_some_and(|day| !(1..=SUNDAY).contains(&day)) {
            return Some("weekday_invalid");
        }
        let subject = self.subject_template.as_deref()?;
        if subject.trim().is_empty() {
            Some("subject_empty")
        } else if !template::braces_paired(subject) {
            Some("subject_brace_stray")
        } else if !template::knows_subject(subject) {
            Some("subject_placeholder_unknown")
        } else {
            None
        }
    }
}

/// The saved settings, or the defaults.
pub async fn load(db: &PgPool) -> Result<MailSettings, sqlx::Error> {
    let stored: Option<(bool, i16, String)> = sqlx::query_as(
        "SELECT enabled, weekday, subject_template
         FROM calendar.post_mail_settings WHERE id = 1",
    )
    .fetch_optional(db)
    .await?;
    Ok(stored.map_or_else(
        MailSettings::default,
        |(enabled, weekday, subject_template)| MailSettings {
            enabled,
            weekday,
            subject_template,
        },
    ))
}

/// Saves what `change` gives.
pub async fn save(db: &PgPool, change: &MailChange) -> Result<(), sqlx::Error> {
    let default = MailSettings::default();
    sqlx::query(
        "INSERT INTO calendar.post_mail_settings AS old
             (id, enabled, weekday, subject_template)
         VALUES (1, COALESCE($1, $4), COALESCE($2, $5), COALESCE($3, $6))
         ON CONFLICT (id) DO UPDATE SET
             enabled = COALESCE($1, old.enabled),
             weekday = COALESCE($2, old.weekday),
             subject_template = COALESCE($3, old.subject_template),
             updated_at = now()",
    )
    .bind(change.enabled)
    .bind(change.weekday)
    .bind(&change.subject_template)
    .bind(default.enabled)
    .bind(default.weekday)
    .bind(default.subject_template)
    .execute(db)
    .await?;
    Ok(())
}
