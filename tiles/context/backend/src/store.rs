//! The pages of the library: what a run reads and writes.

use std::collections::BTreeMap;

use chrono::{DateTime, Utc};
use sha2::{Digest, Sha256};
use skali_module_api::sqlx::{self, PgConnection, PgPool, Row};
use url::Url;

use crate::source::Source;
use crate::{chunk, links};

/// What a page was to the library.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    New,
    Changed,
    Unchanged,
}

pub struct Page<'a> {
    pub path: &'a str,
    pub url: &'a str,
    pub title: &'a str,
    pub markdown: &'a str,
    pub section: &'a str,
    pub links: &'a [String],
    pub fetched: DateTime<Utc>,
}

/// What the library knows of a page before a run.
pub struct Known {
    /// It was not there when last asked for.
    pub gone: bool,
    /// It is a page of the library.
    pub held: bool,
    pub fetched: DateTime<Utc>,
    /// The address it was asked for at.
    url: String,
    /// Where its redirect leads.
    pub redirect_to: Option<String>,
    pub links: Vec<String>,
}

impl Known {
    /// When the page was fetched from the source's site. What is remembered
    /// of another site, which the start address has moved from, is none.
    pub fn fetched_from(&self, source: &Source) -> Option<DateTime<Utc>> {
        self.address(source).map(|_| self.fetched)
    }

    /// The address the page was asked for or found at, if it is of the
    /// source's site.
    pub fn address(&self, source: &Source) -> Option<Url> {
        Url::parse(&self.url)
            .ok()
            .filter(|url| links::ours(url, source))
    }
}

/// Every page of the site that the library knows, by path. Uploaded documents
/// are none of the crawler's.
pub async fn known(db: &PgPool) -> Result<BTreeMap<String, Known>, sqlx::Error> {
    let rows = sqlx::query(
        "SELECT path, status, fetched, url, redirect_to, links FROM context.page WHERE origin = 'site'",
    )
    .fetch_all(db)
    .await?;
    rows.into_iter()
        .map(|row| {
            let status: String = row.try_get("status")?;
            let known = Known {
                gone: status == "gone",
                held: status == "ok",
                fetched: row.try_get("fetched")?,
                url: row.try_get("url")?,
                redirect_to: row.try_get("redirect_to")?,
                links: row.try_get("links")?,
            };
            Ok((row.try_get("path")?, known))
        })
        .collect()
}

/// Forgets a page.
pub async fn remove(db: &PgPool, path: &str) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM context.page WHERE path = $1")
        .bind(path)
        .execute(db)
        .await?;
    Ok(())
}

/// Why a page that was asked for is not in the library.
pub enum Away<'a> {
    Gone,
    /// It redirects, to this page of the site if to one to crawl.
    Moved(Option<&'a str>),
}

/// Takes a page out of the library, and notes why and when it was asked for.
pub async fn away(
    db: &PgPool,
    path: &str,
    url: &str,
    away: Away<'_>,
    fetched: DateTime<Utc>,
) -> Result<(), sqlx::Error> {
    let (status, redirect_to) = match away {
        Away::Gone => ("gone", None),
        Away::Moved(to) => ("redirect", to),
    };
    // A page without text has no chunks
    sqlx::query(
        "WITH unchunked AS (DELETE FROM context.chunk WHERE page = $1)
         INSERT INTO context.page (path, url, title, markdown, hash, fetched, changed, status,
             redirect_to)
         VALUES ($1, $2, '', '', '', $3, $3, $4, $5)
         ON CONFLICT (path) DO UPDATE SET
             url = EXCLUDED.url, title = '', markdown = '', hash = '',
             fetched = EXCLUDED.fetched, changed = EXCLUDED.changed, status = EXCLUDED.status,
             redirect_to = EXCLUDED.redirect_to, links = '{}'",
    )
    .bind(path)
    .bind(url)
    .bind(fetched)
    .bind(status)
    .bind(redirect_to)
    .execute(db)
    .await?;
    Ok(())
}

/// Stores the page as just fetched; `changed` moves only when its Markdown
/// differs from what was stored.
pub async fn store(db: &PgPool, page: &Page<'_>) -> Result<Outcome, sqlx::Error> {
    let hash = Sha256::digest(page.markdown).to_vec();
    let mut transaction = db.begin().await?;
    // `before` sees the table as it was, so it holds the replaced hash
    let before: Option<Vec<u8>> = sqlx::query_scalar(
        "WITH before AS (SELECT hash FROM context.page WHERE path = $1 AND status = 'ok'),
         stored AS (
             INSERT INTO context.page (path, url, title, markdown, hash, fetched, changed,
                 section, links)
             VALUES ($1, $2, $3, $4, $5, $6, $6, $7, $8)
             ON CONFLICT (path) DO UPDATE SET
                 url = EXCLUDED.url, title = EXCLUDED.title, markdown = EXCLUDED.markdown,
                 hash = EXCLUDED.hash, fetched = EXCLUDED.fetched, section = EXCLUDED.section, links = EXCLUDED.links,
                 status = 'ok', redirect_to = NULL,
                 changed = CASE WHEN page.hash = EXCLUDED.hash THEN page.changed
                           ELSE EXCLUDED.changed END
         )
         SELECT (SELECT hash FROM before)",
    )
    .bind(page.path)
    .bind(page.url)
    .bind(page.title)
    .bind(page.markdown)
    .bind(&hash)
    .bind(page.fetched)
    .bind(page.section)
    .bind(page.links)
    .fetch_one(&mut *transaction)
    .await?;
    rechunk(&mut transaction, page).await?;
    transaction.commit().await?;
    Ok(match before {
        None => Outcome::New,
        Some(before) if before == hash => Outcome::Unchanged,
        Some(_) => Outcome::Changed,
    })
}

/// Replaces the page's chunks. Also a page whose text is as before gets them
/// anew: its title may have changed.
pub(crate) async fn rechunk(db: &mut PgConnection, page: &Page<'_>) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM context.chunk WHERE page = $1")
        .bind(page.path)
        .execute(&mut *db)
        .await?;
    for (position, chunk) in (0_i32..).zip(chunk::chunks(page.markdown)) {
        sqlx::query(
            "INSERT INTO context.chunk (page, position, title, headings, body)
             VALUES ($1, $2, $3, $4, regexp_replace($5, '\\[([^]]*)\\]\\([^)]*\\)', '\\1', 'g'))",
        )
        .bind(page.path)
        .bind(position)
        .bind(page.title)
        .bind(chunk.headings.join("\n"))
        .bind(chunk.body)
        .execute(&mut *db)
        .await?;
    }
    Ok(())
}
