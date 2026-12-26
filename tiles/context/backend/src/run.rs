//! The record of crawl runs.

use chrono::{DateTime, Utc};
use skali_module_api::serde::Serialize;
use skali_module_api::sqlx::{self, postgres::PgRow, Connection, PgConnection, PgPool, Row};
use skali_module_api::{Ctx, UserId};

use crate::crawl::Counts;

/// How many runs are kept.
const KEPT: i64 = 20;

/// The key of the advisory lock that a run holds while it is going, and a
/// delete of the source while it takes place.
const LOCK: &str = "hashtextextended('context.crawl', 0)";

/// One run, as recorded.
#[derive(Debug, Serialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Run {
    pub id: i64,
    pub started: DateTime<Utc>,
    pub ended: Option<DateTime<Utc>>,
    /// None when skali itself started it.
    pub started_by: Option<UserId>,
    /// The display name of that user, where the run is shown with it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub started_by_name: Option<String>,
    pub status: String,
    pub new: i64,
    pub changed: i64,
    pub unchanged: i64,
    pub removed: i64,
    pub errors: Vec<String>,
    /// Of a run that is going only.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub progress: Option<Progress>,
}

/// How far a run has come.
#[derive(Debug, Default, Serialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Progress {
    /// The pages asked for before the current one.
    pub fetched: i64,
    /// The pages found so far that are still to be fetched after it.
    pub queue_left: i64,
    /// The path being asked for.
    pub current_page: Option<String>,
}

/// A run that is going.
pub struct Going {
    id: i64,
    /// A connection of its own, outside the pool, that holds the lock. It is
    /// closed when the run is dropped, which gives the lock up whatever
    /// happens to the run.
    lock: Lock,
}

/// Why a run did not start.
pub enum NotStarted {
    AlreadyRunning,
    Database,
}

impl From<sqlx::Error> for NotStarted {
    fn from(_: sqlx::Error) -> Self {
        NotStarted::Database
    }
}

/// The lock of the one run that may be going. It is taken before the source
/// is read, so that the source cannot be deleted from under the run.
pub struct Lock(PgConnection);

impl Lock {
    /// Gives the lock up before the connection closes: the database notices a
    /// closed one only a moment later, and would refuse a crawl until then.
    pub async fn release(mut self) -> Result<(), sqlx::Error> {
        sqlx::query(&format!("SELECT pg_advisory_unlock({LOCK})"))
            .execute(&mut self.0)
            .await?;
        self.0.close().await
    }
}

pub async fn lock(db: &PgPool) -> Result<Lock, NotStarted> {
    let mut lock = db.acquire().await?.detach();
    let locked: bool = sqlx::query_scalar(&format!("SELECT pg_try_advisory_lock({LOCK})"))
        .fetch_one(&mut lock)
        .await?;
    if !locked {
        return Err(NotStarted::AlreadyRunning);
    }
    // With the lock held here, no other run can be going, also not while the
    // one who holds it has yet to record a run
    sqlx::query("UPDATE context.run SET status = 'interrupted' WHERE status = 'running'")
        .execute(&mut lock)
        .await?;
    Ok(Lock(lock))
}

/// Keeps a run from starting until `transaction` ends; false while one is
/// going.
pub async fn hold_back(transaction: &mut PgConnection) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(&format!("SELECT pg_try_advisory_xact_lock({LOCK})"))
        .fetch_one(transaction)
        .await
}

/// Records that a run starts, and forgets the runs before the last ones.
pub async fn record(
    db: &PgPool,
    lock: Lock,
    started_by: Option<UserId>,
) -> Result<Going, sqlx::Error> {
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
    Ok(Going { id, lock })
}

impl Going {
    pub fn id(&self) -> i64 {
        self.id
    }

    /// Records what the run has counted so far and how far it has come.
    pub async fn save(
        &self,
        db: &PgPool,
        counts: &Counts,
        progress: &Progress,
    ) -> Result<(), sqlx::Error> {
        sqlx::query(
            "UPDATE context.run SET fetched = $2, queue_left = $3, current_page = $4
             WHERE id = $1",
        )
        .bind(self.id)
        .bind(progress.fetched)
        .bind(progress.queue_left)
        .bind(&progress.current_page)
        .execute(db)
        .await?;
        self.count(db, counts).await
    }

    async fn count(&self, db: &PgPool, counts: &Counts) -> Result<(), sqlx::Error> {
        sqlx::query(
            "UPDATE context.run SET new = $2, changed = $3, unchanged = $4, removed = $5,
                 errors = $6
             WHERE id = $1",
        )
        .bind(self.id)
        .bind(i64::from(counts.new))
        .bind(i64::from(counts.changed))
        .bind(i64::from(counts.unchanged))
        .bind(i64::from(counts.removed))
        .bind(&counts.errors)
        .execute(db)
        .await?;
        Ok(())
    }

    /// Records how the run ended.
    pub async fn finish(
        self,
        db: &PgPool,
        counts: &Counts,
        failed: bool,
    ) -> Result<(), sqlx::Error> {
        self.count(db, counts).await?;
        let status = match (failed, counts.errors.is_empty()) {
            (true, _) => "failed",
            (false, true) => "done",
            (false, false) => "done_with_errors",
        };
        sqlx::query("UPDATE context.run SET ended = now(), status = $2 WHERE id = $1")
            .bind(self.id)
            .bind(status)
            .execute(db)
            .await?;
        self.lock.release().await
    }
}

fn run(row: PgRow) -> Result<Run, sqlx::Error> {
    let status: String = row.try_get("status")?;
    let progress = match status.as_str() {
        "running" => Some(Progress {
            fetched: row.try_get("fetched")?,
            queue_left: row.try_get("queue_left")?,
            current_page: row.try_get("current_page")?,
        }),
        _ => None,
    };
    Ok(Run {
        id: row.try_get("id")?,
        started: row.try_get("started")?,
        ended: row.try_get("ended")?,
        started_by: row.try_get("started_by")?,
        started_by_name: None,
        status,
        new: row.try_get("new")?,
        changed: row.try_get("changed")?,
        unchanged: row.try_get("unchanged")?,
        removed: row.try_get("removed")?,
        errors: row.try_get("errors")?,
        progress,
    })
}

/// Gives each of the runs that a user started that user's display name.
pub async fn name_starters(ctx: &Ctx, runs: &mut [Run]) -> Result<(), sqlx::Error> {
    let ids: Vec<UserId> = runs.iter().filter_map(|run| run.started_by).collect();
    let names = ctx.display_names(&ids).await?;
    for run in runs {
        run.started_by_name = run.started_by.and_then(|id| names.get(&id).cloned());
    }
    Ok(())
}

/// The runs that are kept, the latest first. A run that is recorded as going
/// while nobody holds the lock was cut off, and is marked interrupted.
pub async fn history(db: &PgPool) -> Result<Vec<Run>, sqlx::Error> {
    // The lock is looked up, not taken: taking it would refuse a run that
    // starts meanwhile
    sqlx::query(&format!(
        "UPDATE context.run SET status = 'interrupted'
         WHERE status = 'running' AND NOT EXISTS (
             SELECT 1 FROM pg_locks
             WHERE locktype = 'advisory' AND objsubid = 1
                 AND database = (SELECT oid FROM pg_database WHERE datname = current_database())
                 AND (classid::bigint << 32) | objid::bigint = {LOCK})"
    ))
    .execute(db)
    .await?;
    let rows = sqlx::query("SELECT * FROM context.run ORDER BY id DESC")
        .fetch_all(db)
        .await?;
    rows.into_iter().map(run).collect()
}
