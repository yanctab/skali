//! The documents an admin uploads. They are pages of the library, so they are
//! searched and read like the crawled ones.

use chrono::{DateTime, Utc};
use sha2::{Digest, Sha256};
use skali_module_api::serde::{Deserialize, Serialize};
use skali_module_api::sqlx::{self, PgConnection, PgPool, Row};
use url::Url;

use crate::store::{self, Page};

/// A document as the preview sends it, and as one is read to be edited.
#[derive(Debug, Serialize, Deserialize)]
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

/// Why a document is not added or changed.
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

// A section is the crawler's or the documents'. What the crawler's are now
// decides, not the names its pages may still have

/// Whether the source has a section of this name.
pub async fn name_of_the_crawler(db: &PgPool, section: &str) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar("SELECT EXISTS (SELECT FROM context.section WHERE name = $1)")
        .bind(section)
        .fetch_one(db)
        .await
}

/// Whether a document is in a section of one of these names.
pub async fn in_any_of(db: &PgPool, sections: &[&str]) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT FROM context.page WHERE origin = 'upload' AND section = ANY($1))",
    )
    .bind(sections)
    .fetch_one(db)
    .await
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

/// The document, to be edited.
pub async fn get(db: &PgPool, id: i64) -> Result<Option<Upload>, sqlx::Error> {
    let row = sqlx::query(
        "SELECT title, section, url, markdown, file_name FROM context.page
         WHERE id = $1 AND origin = 'upload'",
    )
    .bind(id)
    .fetch_optional(db)
    .await?;
    row.map(|row| {
        Ok(Upload {
            title: row.try_get("title")?,
            section: row.try_get("section")?,
            url: row.try_get("url")?,
            markdown: row.try_get("markdown")?,
            file_name: row.try_get("file_name")?,
        })
    })
    .transpose()
}

/// Writes the title, section, address and text over the document's, and its
/// chunks anew; false when there is none. `changed` moves only when the text
/// differs. When the file is replaced, its name is the new one and it was
/// uploaded now; else both stay.
pub async fn update(
    db: &mut PgConnection,
    id: i64,
    document: &Upload,
    replacing: bool,
) -> Result<bool, sqlx::Error> {
    let row = sqlx::query(
        "UPDATE context.page SET url = $2, title = $3, markdown = $4, hash = $5, section = $6,
             changed = CASE WHEN hash = $5 THEN changed ELSE $7 END,
             fetched = CASE WHEN $8 THEN $7 ELSE fetched END,
             file_name = CASE WHEN $8 THEN $9 ELSE file_name END
         WHERE id = $1 AND origin = 'upload'
         RETURNING path, fetched",
    )
    .bind(id)
    .bind(&document.url)
    .bind(&document.title)
    .bind(&document.markdown)
    .bind(Sha256::digest(&document.markdown).to_vec())
    .bind(&document.section)
    .bind(Utc::now())
    .bind(replacing)
    .bind(&document.file_name)
    .fetch_optional(&mut *db)
    .await?;
    let Some(row) = row else {
        return Ok(false);
    };
    let path: String = row.try_get("path")?;
    let page = Page {
        path: &path,
        url: &document.url,
        title: &document.title,
        markdown: &document.markdown,
        section: &document.section,
        links: &[],
        fetched: row.try_get("fetched")?,
    };
    store::rechunk(db, &page).await?;
    Ok(true)
}

/// Deletes the document with its chunks and gives its title; none when there
/// is no such document.
pub async fn delete(db: &mut PgConnection, id: i64) -> Result<Option<String>, sqlx::Error> {
    sqlx::query_scalar(
        "DELETE FROM context.page WHERE id = $1 AND origin = 'upload' RETURNING title",
    )
    .bind(id)
    .fetch_optional(db)
    .await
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
