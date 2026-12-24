//! Full-text search of the library.

use skali_module_api::serde::Serialize;
use skali_module_api::sqlx::{self, PgPool, Row};

/// A chunk that matches a search.
#[derive(Debug, Serialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Hit {
    pub title: String,
    pub heading_path: Vec<String>,
}

/// The chunks of the library's pages that match `query`.
pub async fn search(db: &PgPool, query: &str) -> Result<Vec<Hit>, sqlx::Error> {
    let rows = sqlx::query(
        "SELECT chunk.title, chunk.headings
         FROM context.chunk
         JOIN context.page ON page.path = chunk.page,
              websearch_to_tsquery('swedish', $1) AS wanted
         WHERE page.status = 'ok' AND chunk.search @@ wanted
         ORDER BY ts_rank(chunk.search, wanted) DESC, page.changed DESC, chunk.page, chunk.position",
    )
    .bind(query)
    .fetch_all(db)
    .await?;
    rows.into_iter()
        .map(|row| {
            Ok(Hit {
                title: row.try_get("title")?,
                heading_path: row
                    .try_get::<String, _>("headings")?
                    .lines()
                    .map(str::to_string)
                    .collect(),
            })
        })
        .collect()
}
