//! The record of crawl runs.

use chrono::{DateTime, Utc};
use skali_module_api::serde::Serialize;
use skali_module_api::sqlx::{self, postgres::PgRow, PgPool, Row};
use skali_module_api::UserId;

use crate::crawl::Counts;

/// How many runs are kept.
const KEPT: i64 = 20;

/// One run, as recorded.
#[derive(Debug, Serialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Run {
    pub id: i64,
    pub started: DateTime<Utc>,
    pub ended: Option<DateTime<Utc>>,
    /// None when skali itself started it.
    pub started_by: Option<UserId>,
    pub status: String,
    pub new: i64,
    pub changed: i64,
    pub unchanged: i64,
    pub removed: i64,
    pub errors: Vec<String>,
}

/// A run that is going.
pub struct Going {
    id: i64,
}

/// Records that a run starts, and forgets the runs before the last ones.
pub async fn start(db: &PgPool, started_by: Option<UserId>) -> Result<Going, sqlx::Error> {
    let id = sqlx::query_scalar("INSERT INTO context.run (started_by) VALUES ($1) RETURNING id")
        .bind(started_by)
        .fetch_one(db)
        .await?;
    sqlx::query(
        "DELETE FROM context.run
         WHERE id NOT IN (SELECT id FROM context.run ORDER BY id DESC LIMIT $1)",
    )
    .bind(KEPT)
    .execute(db)
    .await?;
    Ok(Going { id })
}

impl Going {
    /// Records how the run ended.
    pub async fn finish(self, db: &PgPool, counts: &Counts) -> Result<(), sqlx::Error> {
        let status = if counts.errors.is_empty() {
            "done"
        } else {
            "done_with_errors"
        };
        sqlx::query(
            "UPDATE context.run SET ended = now(), status = $2, new = $3, changed = $4,
                 unchanged = $5, removed = $6, errors = $7
             WHERE id = $1",
        )
        .bind(self.id)
        .bind(status)
        .bind(i64::from(counts.new))
        .bind(i64::from(counts.changed))
        .bind(i64::from(counts.unchanged))
        .bind(i64::from(counts.removed))
        .bind(&counts.errors)
        .execute(db)
        .await?;
        Ok(())
    }
}

fn run(row: PgRow) -> Result<Run, sqlx::Error> {
    Ok(Run {
        id: row.try_get("id")?,
        started: row.try_get("started")?,
        ended: row.try_get("ended")?,
        started_by: row.try_get("started_by")?,
        status: row.try_get("status")?,
        new: row.try_get("new")?,
        changed: row.try_get("changed")?,
        unchanged: row.try_get("unchanged")?,
        removed: row.try_get("removed")?,
        errors: row.try_get("errors")?,
    })
}

/// The runs that are kept, the latest first.
pub async fn history(db: &PgPool) -> Result<Vec<Run>, sqlx::Error> {
    let rows = sqlx::query("SELECT * FROM context.run ORDER BY id DESC")
        .fetch_all(db)
        .await?;
    rows.into_iter().map(run).collect()
}
