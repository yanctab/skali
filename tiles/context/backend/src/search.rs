//! Full-text search of the library.

use chrono::{DateTime, Utc};
use skali_module_api::serde::Serialize;
use skali_module_api::sqlx::{self, PgPool, Row};

/// A chunk that matches a search.
#[derive(Debug, Serialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Hit {
    /// The page's id, as `list_documents` gives it.
    pub id: i64,
    pub title: String,
    pub heading_path: Vec<String>,
    /// The text around the match.
    pub extract: String,
    pub url: String,
    pub fetched: DateTime<Utc>,
    pub changed: DateTime<Utc>,
    /// The page is more than twice its section's interval old. One fetched
    /// only once, or of a section that is no more, is never stale.
    pub stale: bool,
    /// An admin uploaded it: `fetched` is when.
    pub uploaded: bool,
}

/// The hits of a search that names no number, and the most one gives.
const DEFAULT_HITS: u32 = 8;
pub const MOST_HITS: u32 = 20;

/// The chunks of the library's pages that match `query`, the best first:
/// those of the section `section` if one is named, at most `max` of them.
pub async fn search(
    db: &PgPool,
    query: &str,
    section: Option<&str>,
    max: Option<u32>,
) -> Result<Vec<Hit>, sqlx::Error> {
    matching(db, query, section, max, false).await
}

/// As [`search`], but of each page only its best chunk, so that `max` counts
/// pages.
pub async fn pages(
    db: &PgPool,
    query: &str,
    section: Option<&str>,
    max: Option<u32>,
) -> Result<Vec<Hit>, sqlx::Error> {
    matching(db, query, section, max, true).await
}

async fn matching(
    db: &PgPool,
    query: &str,
    section: Option<&str>,
    max: Option<u32>,
    one_per_page: bool,
) -> Result<Vec<Hit>, sqlx::Error> {
    let rows = sqlx::query(concat!(
        r#"WITH matched AS (
             SELECT page.id, chunk.title, chunk.headings, page.url, page.fetched, page.changed,
                 page.origin = 'upload' AS uploaded,
                 chunk.body, chunk.page, chunk.position, wanted, section.interval,
                 ts_rank(chunk.search, wanted) AS rank,
                 row_number() OVER (PARTITION BY chunk.page
                     ORDER BY ts_rank(chunk.search, wanted) DESC, chunk.position) AS nth
             FROM context.chunk
             JOIN context.page ON page.path = chunk.page
             LEFT JOIN context.section ON section.name = page.section AND page.origin = 'site',
                  websearch_to_tsquery('swedish', $1) AS wanted
             WHERE page.status = 'ok' AND chunk.search @@ wanted AND ($2 IS NULL OR page.section = $2)
         )
         SELECT id, title, headings, url, fetched, changed, uploaded,
             btrim(regexp_replace(ts_headline('swedish', body, wanted,
                 'StartSel="", StopSel="", MaxFragments=1, MinWords=15, MaxWords=35'), '\s+', ' ', 'g')) AS extract,
"#,
        stale!(),
        r#" AS stale
         FROM matched
         WHERE nth = 1 OR NOT $4
         ORDER BY rank DESC, changed DESC, page, position
         LIMIT $3"#
    ))
    .bind(query)
    .bind(section)
    .bind(i64::from(max.unwrap_or(DEFAULT_HITS).min(MOST_HITS)))
    .bind(one_per_page)
    .fetch_all(db)
    .await?;
    rows.into_iter()
        .map(|row| {
            Ok(Hit {
                id: row.try_get("id")?,
                title: row.try_get("title")?,
                heading_path: row
                    .try_get::<String, _>("headings")?
                    .lines()
                    .map(str::to_string)
                    .collect(),
                extract: row.try_get("extract")?,
                url: row.try_get("url")?,
                fetched: row.try_get("fetched")?,
                changed: row.try_get("changed")?,
                stale: row.try_get("stale")?,
                uploaded: row.try_get("uploaded")?,
            })
        })
        .collect()
}
