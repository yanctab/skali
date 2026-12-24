//! The library as its readers see it: the pages with status `ok`.

use chrono::{DateTime, Utc};
use skali_module_api::serde::Serialize;
use skali_module_api::sqlx::{self, PgPool, Row};

/// A page of the library, without its text.
#[derive(Debug, Serialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Document {
    pub id: i64,
    pub title: String,
    pub url: String,
    pub section: String,
    pub fetched: DateTime<Utc>,
    pub changed: DateTime<Utc>,
}

/// The pages of the library, by section and title: those of the section
/// `section` if one is named.
pub async fn documents(db: &PgPool, section: Option<&str>) -> Result<Vec<Document>, sqlx::Error> {
    let rows = sqlx::query(
        "SELECT id, title, url, section, fetched, changed FROM context.page
         WHERE status = 'ok' AND ($1 IS NULL OR section = $1)
         ORDER BY section, title, path",
    )
    .bind(section)
    .fetch_all(db)
    .await?;
    rows.into_iter()
        .map(|row| {
            Ok(Document {
                id: row.try_get("id")?,
                title: row.try_get("title")?,
                url: row.try_get("url")?,
                section: row.try_get("section")?,
                fetched: row.try_get("fetched")?,
                changed: row.try_get("changed")?,
            })
        })
        .collect()
}
