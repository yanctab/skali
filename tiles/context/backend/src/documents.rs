//! The documents an admin uploads. They are pages of the library, so they are
//! searched and read like the crawled ones.

use chrono::{DateTime, Utc};
use sha2::{Digest, Sha256};
use skali_module_api::serde::{Deserialize, Serialize};
use skali_module_api::sqlx::{self, PgConnection, PgPool, Row};
use url::Url;

use crate::store::{self, Page};

/// A document as the preview sends it.
#[derive(Debug, Deserialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Upload {
    pub title: String,
    pub section: String,
    /// Where the document is also published; empty when nowhere.
    #[serde(default)]
    pub url: String,
    pub markdown: String,
    pub file_name: String,
}

/// Why a document is not added.
#[derive(Debug)]
pub enum Invalid {
    Title,
    Section,
    Url,
}

impl Upload {
    /// The document with its title, section and address tidied, if they are
    /// as they have to be.
    pub fn checked(mut self) -> Result<Upload, Invalid> {
        for field in [&mut self.title, &mut self.section, &mut self.url] {
            *field = field.trim().to_string();
        }
        if self.title.is_empty() {
            return Err(Invalid::Title);
        }
        if self.section.is_empty() {
            return Err(Invalid::Section);
        }
        let web =
            |url: &str| Url::parse(url).is_ok_and(|url| matches!(url.scheme(), "http" | "https"));
        if !self.url.is_empty() && !web(&self.url) {
            return Err(Invalid::Url);
        }
        Ok(self)
    }
}

/// Adds the document with its chunks and gives its id.
pub async fn add(db: &mut PgConnection, document: &Upload) -> Result<i64, sqlx::Error> {
    let now = Utc::now();
    // A path of the site starts with `/`, so this key is never one
    let row = sqlx::query(
        "INSERT INTO context.page (path, url, title, markdown, hash, fetched, changed, section,
             origin, file_name)
         VALUES ('upload:' || gen_random_uuid(), $1, $2, $3, $4, $5, $5, $6, 'upload', $7)
         RETURNING id, path",
    )
    .bind(&document.url)
    .bind(&document.title)
    .bind(&document.markdown)
    .bind(Sha256::digest(&document.markdown).to_vec())
    .bind(now)
    .bind(&document.section)
    .bind(&document.file_name)
    .fetch_one(&mut *db)
    .await?;
    let path: String = row.try_get("path")?;
    let page = Page {
        path: &path,
        url: &document.url,
        title: &document.title,
        markdown: &document.markdown,
        section: &document.section,
        links: &[],
        fetched: now,
    };
    store::rechunk(db, &page).await?;
    row.try_get("id")
}

/// A document as the admin's list has it, without its text.
#[derive(Debug, Serialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Listed {
    pub id: i64,
    pub title: String,
    pub section: String,
    pub file_name: String,
    pub changed: DateTime<Utc>,
}

/// Every uploaded document, by section and title.
pub async fn listed(db: &PgPool) -> Result<Vec<Listed>, sqlx::Error> {
    let rows = sqlx::query(
        "SELECT id, title, section, file_name, changed FROM context.page
         WHERE origin = 'upload'
         ORDER BY section, title, id",
    )
    .fetch_all(db)
    .await?;
    rows.into_iter()
        .map(|row| {
            Ok(Listed {
                id: row.try_get("id")?,
                title: row.try_get("title")?,
                section: row.try_get("section")?,
                file_name: row.try_get("file_name")?,
                changed: row.try_get("changed")?,
            })
        })
        .collect()
}
