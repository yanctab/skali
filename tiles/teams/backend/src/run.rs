//! The record of syncs, and the lock of the one that may be going.

use chrono::{DateTime, Utc};
use skali_module_api::serde::Serialize;
use skali_module_api::sqlx::{self, postgres::PgRow, Connection, PgConnection, PgPool, Row};
use skali_module_api::{Ctx, UserId};

use crate::changes::Changes;
use crate::links::Why;
use crate::practices;

/// How many runs are kept.
const KEPT: i64 = 20;

/// The key of the advisory lock that a sync holds while it is going.
const LOCK: &str = "hashtextextended('teams.sync', 0)";

/// One run, as recorded.
#[derive(Debug, Serialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Run {
    pub id: i64,
    pub started: DateTime<Utc>,
    pub ended: Option<DateTime<Utc>>,
    pub started_by: Option<UserId>,
    /// That user's display name, asked for when the runs are shown.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub started_by_name: Option<String>,
    pub status: String,
    pub added: i64,
    pub updated: i64,
    pub delisted: i64,
    /// Delisted before, and on the list again.
    pub returned: i64,
    pub errors: Vec<String>,
    pub teams: Teams,
    /// The lines that were not read, by team.
    pub unread: Vec<Unread>,
    /// The coaches it could not link to a user.
    pub not_linked: Vec<NotLinked>,
    /// Of a run that is going only.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub progress: Option<Progress>,
}

/// The names of the teams a run says something about, in the order of the
/// list; the names they have now.
#[derive(Debug, Default, Serialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Teams {
    pub added: Vec<String>,
    pub updated: Vec<String>,
    pub delisted: Vec<String>,
    pub returned: Vec<String>,
    pub without_coaches: Vec<String>,
    /// Had coaches from their page before, and now none.
    pub lost_coaches: Vec<String>,
    pub lost_practices: Vec<String>,
}

/// A coach that a run found no one user for, by the names they had then, and
/// the team by the one it has now.
#[derive(Debug, Serialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct NotLinked {
    pub team: String,
    pub coach: String,
    pub why: Why,
}

/// The lines of a team's page that a run could not read.
#[derive(Debug, Serialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Unread {
    /// The team's `id`, by which the line is added by hand.
    pub team_id: i64,
    pub team: String,
    pub lines: Vec<UnreadLine>,
}

#[derive(Debug, Serialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct UnreadLine {
    pub line: String,
    /// It starts with a weekday, so it is a practice if it is anything.
    pub practice: bool,
}

/// How far a run that is going has come.
#[derive(Debug, Serialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Progress {
    /// The team pages gone through.
    pub read: i64,
    pub left: i64,
    /// The one it is at; none before the first and after the last.
    pub current_page: Option<String>,
}

/// The lock of the one sync that may be going: a connection of its own,
/// outside the pool. It is closed when dropped, which gives the lock up
/// whatever happens to the sync.
pub struct Lock(PgConnection);

/// The lock, or none while another sync holds it.
pub async fn lock(db: &PgPool) -> Result<Option<Lock>, sqlx::Error> {
    let mut lock = db.acquire().await?.detach();
    let locked: bool = sqlx::query_scalar(&format!("SELECT pg_try_advisory_lock({LOCK})"))
        .fetch_one(&mut lock)
        .await?;
    Ok(locked.then(|| Lock(lock)))
}

impl Lock {
    /// Gives the lock up before the connection closes: the database notices a
    /// closed one only a moment later, and would refuse a sync until then.
    pub async fn release(mut self) -> Result<(), sqlx::Error> {
        sqlx::query(&format!("SELECT pg_advisory_unlock({LOCK})"))
            .execute(&mut self.0)
            .await?;
        self.0.close().await
    }
}

/// A run that is going.
pub struct Going {
    id: i64,
    lock: Lock,
}

/// Records that a run starts, and forgets the runs before the last ones.
pub async fn record(db: &PgPool, lock: Lock, by: Option<UserId>) -> Result<Going, sqlx::Error> {
    // With the lock held, no other run can be going
    sqlx::query("UPDATE teams.run SET status = 'interrupted' WHERE status = 'running'")
        .execute(db)
        .await?;
    let id = sqlx::query_scalar("INSERT INTO teams.run (started_by) VALUES ($1) RETURNING id")
        .bind(by)
        .fetch_one(db)
        .await?;
    sqlx::query(
        "DELETE FROM teams.run
         WHERE id NOT IN (SELECT id FROM teams.run ORDER BY id DESC LIMIT $1)",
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

    /// Records how the run ended: the numbers of teams added, updated, delisted
    /// and back again and the pages that failed, or why it failed.
    pub async fn finish(
        self,
        db: &PgPool,
        result: Result<&Changes, &str>,
    ) -> Result<(), sqlx::Error> {
        let (status, counts, errors) = match result {
            Ok(changes) => {
                let errors: Vec<String> = changes
                    .failed
                    .iter()
                    .map(|page| format!("{} ({}): {}", page.name, page.path, page.why))
                    .collect();
                let status = match errors.is_empty() {
                    true => "done",
                    false => "done_with_errors",
                };
                let counts = [
                    changes.added,
                    changes.updated,
                    changes.delisted.len(),
                    changes.returned.len(),
                ];
                (status, counts, errors)
            }
            Err(why) => ("failed", [0; 4], vec![why.to_string()]),
        };
        let [added, updated, delisted, returned] =
            counts.map(|count| i64::try_from(count).unwrap_or(i64::MAX));
        sqlx::query(
            "UPDATE teams.run SET ended = now(), status = $2, added = $3, updated = $4,
                 errors = $5, delisted = $6, returned = $7
             WHERE id = $1",
        )
        .bind(self.id)
        .bind(status)
        .bind(added)
        .bind(updated)
        .bind(errors)
        .bind(delisted)
        .bind(returned)
        .execute(db)
        .await?;
        self.lock.release().await
    }
}

/// Records how far a run that is going has come: the team pages read and
/// left, and the one it is at.
pub async fn progress(
    db: &PgPool,
    id: i64,
    read: usize,
    left: usize,
    page: Option<&str>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE teams.run SET fetched = $2, queue_left = $3, current_page = $4 WHERE id = $1",
    )
    .bind(id)
    .bind(i64::try_from(read).unwrap_or(i64::MAX))
    .bind(i64::try_from(left).unwrap_or(i64::MAX))
    .bind(page)
    .execute(db)
    .await?;
    Ok(())
}

fn run(row: PgRow) -> Result<Run, sqlx::Error> {
    let status: String = row.try_get("status")?;
    let progress = match status.as_str() {
        "running" => Some(Progress {
            read: row.try_get("fetched")?,
            left: row.try_get("queue_left")?,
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
        added: row.try_get("added")?,
        updated: row.try_get("updated")?,
        delisted: row.try_get("delisted")?,
        returned: row.try_get("returned")?,
        errors: row.try_get("errors")?,
        teams: Teams::default(),
        unread: Vec::new(),
        not_linked: Vec::new(),
        progress,
    })
}

/// Fills in the display names of the users who started these runs.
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
    // The lock is looked up, not taken: taking it would refuse a sync that
    // starts meanwhile
    sqlx::query(&format!(
        "UPDATE teams.run SET status = 'interrupted'
         WHERE status = 'running' AND NOT EXISTS (
             SELECT 1 FROM pg_locks
             WHERE locktype = 'advisory' AND objsubid = 1
                 AND database = (SELECT oid FROM pg_database WHERE datname = current_database())
                 AND (classid::bigint << 32) | objid::bigint = {LOCK})"
    ))
    .execute(db)
    .await?;
    let rows = sqlx::query("SELECT * FROM teams.run ORDER BY id DESC")
        .fetch_all(db)
        .await?;
    let mut runs: Vec<Run> = rows.into_iter().map(run).collect::<Result<_, _>>()?;
    add_teams(db, &mut runs).await?;
    add_unread(db, &mut runs).await?;
    add_not_linked(db, &mut runs).await?;
    Ok(runs)
}

async fn add_teams(db: &PgPool, runs: &mut [Run]) -> Result<(), sqlx::Error> {
    let rows = sqlx::query(
        "SELECT r.run_id, r.kind, t.name FROM teams.run_team r
         JOIN teams.team t ON t.id = r.team_id ORDER BY t.position, t.id",
    )
    .fetch_all(db)
    .await?;
    for row in rows {
        let id: i64 = row.try_get("run_id")?;
        let Some(run) = runs.iter_mut().find(|run| run.id == id) else {
            continue;
        };
        let teams = match row.try_get("kind")? {
            "added" => &mut run.teams.added,
            "updated" => &mut run.teams.updated,
            "delisted" => &mut run.teams.delisted,
            "returned" => &mut run.teams.returned,
            "without_coaches" => &mut run.teams.without_coaches,
            "lost_coaches" => &mut run.teams.lost_coaches,
            _ => &mut run.teams.lost_practices,
        };
        teams.push(row.try_get("name")?);
    }
    Ok(())
}

async fn add_not_linked(db: &PgPool, runs: &mut [Run]) -> Result<(), sqlx::Error> {
    let rows = sqlx::query(
        "SELECT u.run_id, t.name AS team, u.name AS coach, u.several
         FROM teams.run_unlinked u
         JOIN teams.team t ON t.id = u.team_id ORDER BY u.run_id, u.position",
    )
    .fetch_all(db)
    .await?;
    for row in rows {
        let id: i64 = row.try_get("run_id")?;
        let Some(run) = runs.iter_mut().find(|run| run.id == id) else {
            continue;
        };
        run.not_linked.push(NotLinked {
            team: row.try_get("team")?,
            coach: row.try_get("coach")?,
            why: match row.try_get("several")? {
                true => Why::SeveralUsers,
                false => Why::NoUser,
            },
        });
    }
    Ok(())
}

async fn add_unread(db: &PgPool, runs: &mut [Run]) -> Result<(), sqlx::Error> {
    let rows = sqlx::query(
        "SELECT u.run_id, u.team_id, t.name, u.line FROM teams.unread_line u
         JOIN teams.team t ON t.id = u.team_id ORDER BY u.run_id, t.position, t.id, u.position",
    )
    .fetch_all(db)
    .await?;
    let mut before = None;
    for row in rows {
        let id: i64 = row.try_get("run_id")?;
        let team: i64 = row.try_get("team_id")?;
        let Some(run) = runs.iter_mut().find(|run| run.id == id) else {
            continue;
        };
        // Two teams may have the same name
        if before != Some((id, team)) {
            run.unread.push(Unread {
                team_id: team,
                team: row.try_get("name")?,
                lines: Vec::new(),
            });
            before = Some((id, team));
        }
        if let Some(unread) = run.unread.last_mut() {
            let line: String = row.try_get("line")?;
            unread.lines.push(UnreadLine {
                practice: practices::starts_with_weekday(&line),
                line,
            });
        }
    }
    Ok(())
}
