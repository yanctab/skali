//! The stored settings of the weekly mail of the weekend post.

use skali_module_api::serde::{Deserialize, Serialize};
use skali_module_api::sqlx::{self, PgPool};

use super::names::Language;
use super::{template, texts};

/// Sunday, as the weekdays are numbered: 1 is Monday.
const SUNDAY: i16 = 7;

/// The most characters a subject has, as it is written.
const SUBJECT_MOST: usize = 150;

#[derive(Debug, Serialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct MailSettings {
    pub enabled: bool,
    pub weekday: i16,
    pub subject_template: String,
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
        } else if subject.chars().count() > SUBJECT_MOST {
            Some("subject_too_long")
        } else if !template::braces_paired(subject) {
            Some("subject_brace_stray")
        } else if !template::knows_subject(subject) {
            Some("subject_placeholder_unknown")
        } else {
            None
        }
    }
}

/// The saved settings, with the defaults for what is not saved: off, Sunday
/// and the subject of `language`.
pub async fn load(db: &PgPool, language: Language) -> Result<MailSettings, sqlx::Error> {
    let stored: Option<(bool, i16, Option<String>)> = sqlx::query_as(
        "SELECT enabled, weekday, subject_template
         FROM calendar.post_mail_settings WHERE id = 1",
    )
    .fetch_optional(db)
    .await?;
    let (enabled, weekday, subject) = stored.unwrap_or((false, SUNDAY, None));
    Ok(MailSettings {
        enabled,
        weekday,
        subject_template: subject.unwrap_or_else(|| texts::of(language).subject.to_string()),
    })
}

/// Saves what `change` gives.
pub async fn save(db: &PgPool, change: &MailChange) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO calendar.post_mail_settings AS old
             (id, enabled, weekday, subject_template)
         VALUES (1, COALESCE($1, false), COALESCE($2, $4), $3)
         ON CONFLICT (id) DO UPDATE SET
             enabled = COALESCE($1, old.enabled),
             weekday = COALESCE($2, old.weekday),
             subject_template = COALESCE($3, old.subject_template),
             updated_at = now()",
    )
    .bind(change.enabled)
    .bind(change.weekday)
    .bind(&change.subject_template)
    .bind(SUNDAY)
    .execute(db)
    .await?;
    Ok(())
}
