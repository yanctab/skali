//! The pages of the library: what a run reads and writes.

use std::collections::BTreeMap;


use chrono::{DateTime, Utc};
use sha2::{Digest, Sha256};
use skali_module_api::sqlx::{self, PgPool};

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
    pub fetched: DateTime<Utc>,
}

/// What the library knows of a page before a run.
pub struct Known {
    /// It was not there when last asked for.
    pub gone: bool,
    /// It is a page of the library.
    pub held: bool,
    pub fetched: DateTime<Utc>,
    /// Where its redirect leads.
    pub redirect_to: Option<String>,
}

/// Every page the library knows, by path.
pub async fn known(db: &PgPool) -> Result<BTreeMap<String, Known>, sqlx::Error> {
    let rows: Vec<(String, String, DateTime<Utc>, Option<String>)> =
        sqlx::query_as("SELECT path, status, fetched, redirect_to FROM context.page")
            .fetch_all(db)
            .await?;
    Ok(rows
        .into_iter()
        .map(|(path, status, fetched, redirect_to)| {
            let known = Known {
                gone: status == "gone",
                held: status == "ok",
                fetched,
                redirect_to,
            };
            (path, known)
        })
        .collect())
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
    sqlx::query(
        "INSERT INTO context.page (path, url, title, markdown, hash, fetched, changed, status,
             redirect_to)
         VALUES ($1, $2, '', '', '', $3, $3, $4, $5)
         ON CONFLICT (path) DO UPDATE SET
             url = EXCLUDED.url, title = '', markdown = '', hash = '',
             fetched = EXCLUDED.fetched, changed = EXCLUDED.changed, status = EXCLUDED.status,
             redirect_to = EXCLUDED.redirect_to",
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
    // `before` sees the table as it was, so it holds the replaced hash
    let before: Option<Vec<u8>> = sqlx::query_scalar(
        "WITH before AS (SELECT hash FROM context.page WHERE path = $1 AND status = 'ok'),
         stored AS (
             INSERT INTO context.page (path, url, title, markdown, hash, fetched, changed,
                 section)
             VALUES ($1, $2, $3, $4, $5, $6, $6, $7)
             ON CONFLICT (path) DO UPDATE SET
                 url = EXCLUDED.url, title = EXCLUDED.title, markdown = EXCLUDED.markdown,
                 hash = EXCLUDED.hash, fetched = EXCLUDED.fetched, section = EXCLUDED.section,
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
    .fetch_one(db)
    .await?;
    Ok(match before {
        None => Outcome::New,
        Some(before) if before == hash => Outcome::Unchanged,
        Some(_) => Outcome::Changed,
    })
}
