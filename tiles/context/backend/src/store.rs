//! Writing a fetched page to the library.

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
}

/// Stores the page as just fetched; `changed` moves only when its Markdown
/// differs from what was stored.
pub async fn store(db: &PgPool, page: &Page<'_>) -> Result<Outcome, sqlx::Error> {
    let hash = Sha256::digest(page.markdown).to_vec();
    // `before` sees the table as it was, so it holds the replaced hash
    let before: Option<Vec<u8>> = sqlx::query_scalar(
        "WITH before AS (SELECT hash FROM context.page WHERE path = $1),
         stored AS (
             INSERT INTO context.page (path, url, title, markdown, hash, fetched, changed)
             VALUES ($1, $2, $3, $4, $5, now(), now())
             ON CONFLICT (path) DO UPDATE SET
                 url = EXCLUDED.url, title = EXCLUDED.title, markdown = EXCLUDED.markdown,
                 hash = EXCLUDED.hash, fetched = EXCLUDED.fetched,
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
    .fetch_one(db)
    .await?;
    Ok(match before {
        None => Outcome::New,
        Some(before) if before == hash => Outcome::Unchanged,
        Some(_) => Outcome::Changed,
    })
}
