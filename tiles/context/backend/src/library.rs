//! The library as its readers see it: the pages with status `ok`.

use chrono::{DateTime, Utc};
use skali_module_api::serde::Serialize;
use skali_module_api::sqlx::{self, postgres::PgRow, PgExecutor, PgPool, Row};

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
    /// An admin uploaded it: `fetched` is when.
    pub uploaded: bool,
}

/// Whether a page of the library may be out of date.
#[derive(Debug, Serialize)]
#[serde(crate = "skali_module_api::serde", rename_all = "lowercase")]
pub enum Freshness {
    Current,
    /// More than twice its section's interval old, as a search hit says it.
    Stale,
}

/// A page as the admin's list has it.
#[derive(Debug, Serialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Listed {
    #[serde(flatten)]
    pub document: Document,
    pub status: Freshness,
}

/// One page as the admin reads it.
#[derive(Debug, Serialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Page {
    #[serde(flatten)]
    pub listed: Listed,
    /// The text as the library holds it.
    pub markdown: String,
}

/// Every page of the site in the library with how fresh it is, by section and
/// title.
pub async fn listed(db: &PgPool) -> Result<Vec<Listed>, sqlx::Error> {
    admin_rows(db, None).await?.iter().map(as_listed).collect()
}

/// How many pages of the site the library has.
pub async fn count<'a>(db: impl PgExecutor<'a>) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar("SELECT count(*) FROM context.page WHERE status = 'ok' AND origin = 'site'")
        .fetch_one(db)
        .await
}

/// The page `id`, if the library has it.
pub async fn page(db: &PgPool, id: i64) -> Result<Option<Page>, sqlx::Error> {
    admin_rows(db, Some(id))
        .await?
        .first()
        .map(|row| {
            Ok(Page {
                listed: as_listed(row)?,
                markdown: row.try_get("markdown")?,
            })
        })
        .transpose()
}

/// The library's pages as the admin sees them: those of the site without their
/// text, or the page `id` with it, wherever it comes from.
async fn admin_rows(db: &PgPool, id: Option<i64>) -> Result<Vec<PgRow>, sqlx::Error> {
    sqlx::query(concat!(
        "SELECT page.id, page.title, page.url, page.section, page.fetched, page.changed,
             page.origin = 'upload' AS uploaded,
             CASE WHEN $1 IS NOT NULL THEN page.markdown END AS markdown, ",
        stale!(),
        " AS stale
         FROM context.page
         LEFT JOIN context.section ON section.name = page.section AND page.origin = 'site'
         WHERE page.status = 'ok'
             AND CASE WHEN $1 IS NULL THEN page.origin = 'site' ELSE page.id = $1 END
         ORDER BY page.section, page.title, page.path"
    ))
    .bind(id)
    .fetch_all(db)
    .await
}

fn as_listed(row: &PgRow) -> Result<Listed, sqlx::Error> {
    Ok(Listed {
        document: documented(row)?,
        status: if row.try_get("stale")? {
            Freshness::Stale
        } else {
            Freshness::Current
        },
    })
}

fn documented(row: &PgRow) -> Result<Document, sqlx::Error> {
    Ok(Document {
        id: row.try_get("id")?,
        title: row.try_get("title")?,
        url: row.try_get("url")?,
        section: row.try_get("section")?,
        fetched: row.try_get("fetched")?,
        changed: row.try_get("changed")?,
        uploaded: row.try_get("uploaded")?,
    })
}

/// The pages of the library, by section and title: those of the section
/// `section` if one is named.
pub async fn documents(db: &PgPool, section: Option<&str>) -> Result<Vec<Document>, sqlx::Error> {
    let rows = sqlx::query(
        "SELECT id, title, url, section, fetched, changed, origin = 'upload' AS uploaded
         FROM context.page
         WHERE status = 'ok' AND ($1 IS NULL OR section = $1)
         ORDER BY section, title, path",
    )
    .bind(section)
    .fetch_all(db)
    .await?;
    rows.iter().map(documented).collect()
}

/// The page `id` as Markdown, headed by its title, source and dates. An
/// uploaded document is headed by when it was uploaded, and has a source only
/// if it is published at an address.
pub async fn document(db: &PgPool, id: i64) -> Result<Option<String>, sqlx::Error> {
    let row = sqlx::query(
        "SELECT title, url, fetched, changed, markdown, origin = 'upload' AS uploaded
         FROM context.page
         WHERE id = $1 AND status = 'ok'",
    )
    .bind(id)
    .fetch_optional(db)
    .await?;
    row.map(|row| {
        let day = |column| {
            row.try_get::<DateTime<Utc>, _>(column)
                .map(|at| at.format("%Y-%m-%d").to_string())
        };
        let url: String = row.try_get("url")?;
        let source = if url.is_empty() {
            String::new()
        } else {
            format!("Source: {url}\n")
        };
        let fetched = if row.try_get("uploaded")? {
            "Uploaded"
        } else {
            "Fetched"
        };
        Ok(format!(
            "# {}\n\n{source}{fetched}: {}\nChanged: {}\n\n{}",
            row.try_get::<String, _>("title")?,
            day("fetched")?,
            day("changed")?,
            row.try_get::<String, _>("markdown")?
        ))
    })
    .transpose()
}
