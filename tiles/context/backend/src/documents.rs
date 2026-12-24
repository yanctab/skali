//! The documents an admin uploads. They are pages of the library, so they are
//! searched and read like the crawled ones.

use chrono::Utc;
use sha2::{Digest, Sha256};
use skali_module_api::serde::Deserialize;
use skali_module_api::sqlx::{self, PgConnection, Row};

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
