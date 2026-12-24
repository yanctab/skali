//! The queries of the `context` module. Its tables are in the schema `context`.

use skali_module_api::sqlx::{self, postgres::PgRow, PgConnection, PgPool, Row};

use crate::source::{Interval, Section, Source};

fn number(row: &PgRow, column: &str) -> Result<u32, sqlx::Error> {
    u32::try_from(row.try_get::<i64, _>(column)?)
        .map_err(|error| sqlx::Error::Decode(Box::new(error)))
}

fn section(row: PgRow) -> Result<Section, sqlx::Error> {
    Ok(Section {
        name: row.try_get("name")?,
        description: row.try_get("description")?,
        patterns: row.try_get("patterns")?,
        interval: Interval::from(row.try_get::<String, _>("interval")?),
    })
}

/// The source, if one is set up.
pub async fn load(db: &PgPool) -> Result<Option<Source>, sqlx::Error> {
    let Some(row) = sqlx::query("SELECT * FROM context.source")
        .fetch_optional(db)
        .await?
    else {
        return Ok(None);
    };
    let sections = sqlx::query("SELECT * FROM context.section ORDER BY position")
        .fetch_all(db)
        .await?;
    let excludes = sqlx::query_scalar("SELECT pattern FROM context.exclude ORDER BY position")
        .fetch_all(db)
        .await?;
    Ok(Some(Source {
        start_url: row.try_get("start_url")?,
        other_urls: row.try_get("other_urls")?,
        sections: sections
            .into_iter()
            .map(section)
            .collect::<Result<_, _>>()?,
        excludes,
        pause_ms: number(&row, "pause_ms")?,
        max_pages: number(&row, "max_pages")?,
        user_agent: row.try_get("user_agent")?,
        content_ids: row.try_get("content_ids")?,
        cut_at: row.try_get("cut_at")?,
        remove: row.try_get("remove")?,
    }))
}

/// Sets up the source, or replaces the settings it had.
pub async fn save(db: &PgPool, source: &Source) -> Result<(), sqlx::Error> {
    let mut transaction = db.begin().await?;
    // The row is written first: its lock holds a second save back
    sqlx::query(
        "INSERT INTO context.source (start_url, other_urls, pause_ms, max_pages, user_agent,
             content_ids, cut_at, remove)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
         ON CONFLICT (only_one) DO UPDATE SET
             (start_url, other_urls, pause_ms, max_pages, user_agent, content_ids, cut_at,
              remove, updated_at) =
             (EXCLUDED.start_url, EXCLUDED.other_urls, EXCLUDED.pause_ms, EXCLUDED.max_pages,
              EXCLUDED.user_agent, EXCLUDED.content_ids, EXCLUDED.cut_at, EXCLUDED.remove, now())",
    )
    .bind(&source.start_url)
    .bind(&source.other_urls)
    .bind(i64::from(source.pause_ms))
    .bind(i64::from(source.max_pages))
    .bind(&source.user_agent)
    .bind(&source.content_ids)
    .bind(&source.cut_at)
    .bind(&source.remove)
    .execute(&mut *transaction)
    .await?;
    sqlx::query("DELETE FROM context.section")
        .execute(&mut *transaction)
        .await?;
    for (position, section) in (0_i32..).zip(&source.sections) {
        sqlx::query(
            "INSERT INTO context.section (position, name, description, patterns, interval)
             VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(position)
        .bind(&section.name)
        .bind(&section.description)
        .bind(&section.patterns)
        .bind(section.interval.as_str())
        .execute(&mut *transaction)
        .await?;
    }
    sqlx::query("DELETE FROM context.exclude")
        .execute(&mut *transaction)
        .await?;
    for (position, pattern) in (0_i32..).zip(&source.excludes) {
        sqlx::query("INSERT INTO context.exclude (position, pattern) VALUES ($1, $2)")
            .bind(position)
            .bind(pattern)
            .execute(&mut *transaction)
            .await?;
    }
    transaction.commit().await
}

/// Deletes the source with its sections, excludes and pages; false when none
/// is set up. The history of runs and the uploaded documents stay.
pub async fn delete(transaction: &mut PgConnection) -> Result<bool, sqlx::Error> {
    // A page takes its chunks with it
    for from in ["page WHERE origin = 'site'", "section", "exclude"] {
        sqlx::query(&format!("DELETE FROM context.{from}"))
            .execute(&mut *transaction)
            .await?;
    }
    let source = sqlx::query("DELETE FROM context.source")
        .execute(transaction)
        .await?;
    Ok(source.rows_affected() > 0)
}
