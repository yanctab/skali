//! A sync: what a feed changes of a season's stored games, and the one
//! function every kind of sync goes through.

use std::collections::{HashMap, HashSet};
use std::future::Future;
use std::time::Instant;

use chrono::{DateTime, NaiveDate, Utc};
use skali_module_api::serde::Serialize;
use skali_module_api::sqlx::{self, Connection, PgConnection, PgExecutor, PgPool};

use crate::games::{list_games, Filter, Stored};
use crate::repo;
use crate::season::Season;
use crate::source::{Game, Games, Source, Status};

/// Who or what started a sync.
#[derive(Debug, Clone, Copy)]
pub enum Trigger {
    /// The button Sync now.
    Manual,
    Cli,
    /// A planned date, at `skali tick`.
    Schedule,
}

impl Trigger {
    pub fn as_str(self) -> &'static str {
        match self {
            Trigger::Manual => "manual",
            Trigger::Cli => "cli",
            Trigger::Schedule => "schedule",
        }
    }
}

/// Who a sync is for.
#[derive(Debug, Clone, Copy)]
pub struct By {
    pub trigger: Trigger,
    /// The user who started it, when one did.
    pub actor: Option<i64>,
    /// The user has said that many games may be deleted.
    pub confirmed: bool,
}

/// How a run ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(crate = "skali_module_api::serde", rename_all = "lowercase")]
pub enum Outcome {
    Ok,
    Failed,
    Stopped,
}

impl Outcome {
    pub fn as_str(self) -> &'static str {
        match self {
            Outcome::Ok => "ok",
            Outcome::Failed => "failed",
            Outcome::Stopped => "stopped",
        }
    }
}

/// How many games a sync changes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Counts {
    pub added: i32,
    pub updated: i32,
    pub cancelled: i32,
    pub deleted: i32,
}

/// One sync, as the log has it.
#[derive(Debug, Clone, Serialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Run {
    pub id: i64,
    pub trigger: String,
    pub actor_user_id: Option<i64>,
    pub started_at: DateTime<Utc>,
    pub finished_at: DateTime<Utc>,
    pub result: Outcome,
    #[serde(flatten)]
    pub counts: Counts,
    pub error: Option<String>,
}

/// What a feed changes of the stored games.
#[derive(Debug, Default, Serialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Changes {
    pub added: Vec<Game>,
    /// As they are to be; so with the two below.
    pub updated: Vec<Stored>,
    pub cancelled: Vec<Stored>,
    #[serde(skip)]
    pub unchanged: Vec<Stored>,
    pub deleted: Vec<Stored>,
    /// How many games were stored on the days of the window.
    #[serde(skip)]
    pub in_window: usize,
}

impl Changes {
    pub fn counts(&self) -> Counts {
        let count = |games: usize| i32::try_from(games).unwrap_or(i32::MAX);
        Counts {
            added: count(self.added.len()),
            updated: count(self.updated.len()),
            cancelled: count(self.cancelled.len()),
            deleted: count(self.deleted.len()),
        }
    }

    /// Why a sync may not make these changes unconfirmed, when it may not:
    /// it would delete more than half of the games stored on these days.
    pub fn stop(&self, feed: &Games) -> Option<String> {
        (self.deleted.len() * 2 > self.in_window).then(|| {
            format!(
                "it would delete {} of the {} stored games from {} to {}, which is more than half",
                self.deleted.len(),
                self.in_window,
                feed.from,
                feed.to,
            )
        })
    }
}

/// What the games of a feed, which are those in its window, change of the
/// stored games of a season.
///
/// A game is known by its source id, also when what is stored of it is from
/// before the window. Only a stored game in the window can be deleted.
pub fn changes(stored: Vec<Stored>, feed: &Games) -> Changes {
    let mut in_feed: HashMap<&str, &Game> = feed
        .games
        .iter()
        .map(|game| (game.source_ref.as_str(), game))
        .collect();
    let mut changes = Changes::default();
    // Events that are there but cannot be read: a stored game of one stays
    let unread: HashSet<&str> = feed
        .skipped
        .iter()
        .map(|skipped| skipped.source_ref.as_str())
        .collect();
    for Stored {
        id,
        season_id,
        game: old,
    } in stored
    {
        let in_window = (feed.from..=feed.to).contains(&old.starts_at.date_naive());
        changes.in_window += usize::from(in_window);
        let Some(new) = in_feed.remove(old.source_ref.as_str()) else {
            if in_window && !unread.contains(old.source_ref.as_str()) {
                changes.deleted.push(Stored {
                    id,
                    season_id,
                    game: old,
                });
            }
            continue;
        };
        let cancels = new.status == Status::Cancelled && old.status != Status::Cancelled;
        let list = if cancels {
            &mut changes.cancelled
        } else if *new != old {
            &mut changes.updated
        } else {
            &mut changes.unchanged
        };
        list.push(Stored {
            id,
            season_id,
            game: new.clone(),
        });
    }
    // In the order of the feed
    changes.added = feed
        .games
        .iter()
        .filter(|game| in_feed.contains_key(game.source_ref.as_str()))
        .cloned()
        .collect();
    changes
}

/// Why there is no run.
#[derive(Debug)]
pub enum SyncError {
    NoSource,
    /// The season was deleted after it was read.
    SeasonUnknown,
    /// Another sync of the season is running.
    AlreadyRunning,
    /// The feed of a dry run could not be read.
    Feed(String),
    /// The log could not be written, or the database could not be reached.
    /// No game has changed.
    Database,
}

/// Brings the stored games of a season up to date with its source, and
/// writes the run to the log. `feed` gives the feed, or why it cannot be had.
///
/// One sync of a season runs at a time: a second one is refused, reads no
/// feed and leaves no run. So is one of a season that has been deleted.
///
/// The games change in one transaction, together with the run that says so.
/// A run that changes none is written once its changes are undone, back to a
/// savepoint: the lock stays, so the season is not deleted before the run is
/// in.
pub async fn sync(
    db: &PgPool,
    season: &Season,
    feed: impl Future<Output = Result<Vec<u8>, String>>,
    by: By,
    now: DateTime<Utc>,
) -> Result<Run, SyncError> {
    run_and_settle(db, season, feed, by, now, &[]).await
}

/// The sync of planned dates: [`sync`] with no user, never confirmed, which
/// also settles the dates in `due` with its run. It does so in the same
/// transaction, so that a date is never done without a sync; a sync that
/// leaves no run leaves them as they are.
pub async fn scheduled(
    db: &PgPool,
    season: &Season,
    feed: impl Future<Output = Result<Vec<u8>, String>>,
    due: &[NaiveDate],
    now: DateTime<Utc>,
) -> Result<Run, SyncError> {
    let by = By {
        trigger: Trigger::Schedule,
        actor: None,
        confirmed: false,
    };
    run_and_settle(db, season, feed, by, now, due).await
}

async fn run_and_settle(
    db: &PgPool,
    season: &Season,
    feed: impl Future<Output = Result<Vec<u8>, String>>,
    by: By,
    now: DateTime<Utc>,
    due: &[NaiveDate],
) -> Result<Run, SyncError> {
    let source = season.source.as_ref().ok_or(SyncError::NoSource)?;
    let clock = Instant::now();
    let not_written = |_: sqlx::Error| SyncError::Database;
    // Taken before the feed is read, and gone with the transaction, however
    // that ends
    let mut transaction = db.begin().await.map_err(not_written)?;
    if !repo::lock_sync(&mut transaction, season.id)
        .await
        .map_err(not_written)?
    {
        return Err(SyncError::AlreadyRunning);
    }
    // Looked for under the lock: a deletion holds it too
    if !repo::season_exists(&mut transaction, season.id)
        .await
        .map_err(not_written)?
    {
        return Err(SyncError::SeasonUnknown);
    }
    let times = (now, clock);
    let mut games = transaction.begin().await.map_err(not_written)?;
    let done = match apply(&mut games, season, source, feed, by, times).await {
        Ok(run) => games.commit().await.map(|()| run).map_err(Undone::from),
        Err(undone) => {
            // Undone before the run that says so is written. Should this
            // fail, so does that write, and nothing is committed
            games.rollback().await.map_err(not_written)?;
            Err(undone)
        }
    };
    let run = match done {
        Ok(run) => run,
        Err(undone) => {
            let (outcome, counts, error) = match undone {
                Undone::Stopped(counts, why) => (Outcome::Stopped, counts, why),
                Undone::Failed(why) => (Outcome::Failed, Counts::default(), why),
            };
            let ended = (outcome, counts, Some(error.as_str()));
            let times = (now, finished(now, clock));
            repo::insert_run(&mut *transaction, season.id, by, times, ended)
                .await
                .map_err(not_written)?
        }
    };
    let settled = (run.id, run.result == Outcome::Ok);
    repo::settle_dates(&mut transaction, season.id, due, settled)
        .await
        .map_err(not_written)?;
    transaction.commit().await.map_err(not_written)?;
    Ok(run)
}

/// When a sync that started at `now`, as `clock` did, is over.
fn finished(now: DateTime<Utc>, clock: Instant) -> DateTime<Utc> {
    now + clock.elapsed()
}

/// What a sync would do, without doing it.
#[derive(Debug, Serialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Preview {
    #[serde(flatten)]
    pub feed: Games,
    #[serde(flatten)]
    pub changes: Changes,
    /// Why the sync would stop, when it would.
    pub would_stop: Option<String>,
}

/// What [`sync`] would change. It takes no lock and writes nothing.
pub async fn preview(
    db: &PgPool,
    season: &Season,
    feed: impl Future<Output = Result<Vec<u8>, String>>,
    confirmed: bool,
    now: DateTime<Utc>,
) -> Result<Preview, SyncError> {
    let source = season.source.as_ref().ok_or(SyncError::NoSource)?;
    let games = read(season, source, feed, now)
        .await
        .map_err(SyncError::Feed)?;
    let changes = compare(db, season, &games)
        .await
        .map_err(|_| SyncError::Database)?;
    let would_stop = changes.stop(&games).filter(|_| !confirmed);
    Ok(Preview {
        feed: games,
        changes,
        would_stop,
    })
}

/// The games of the season's feed in the window at `now`.
async fn read(
    season: &Season,
    source: &Source,
    feed: impl Future<Output = Result<Vec<u8>, String>>,
    now: DateTime<Utc>,
) -> Result<Games, String> {
    let feed = feed.await?;
    source
        .games(&feed, (season.starts_on, season.ends_on), now)
        .map_err(|error| error.to_string())
}

/// What the feed's games change of those stored for the season.
async fn compare(
    db: impl PgExecutor<'_>,
    season: &Season,
    feed: &Games,
) -> Result<Changes, sqlx::Error> {
    let filter = Filter {
        season: Some(season.id),
        ..Filter::default()
    };
    Ok(changes(list_games(db, &filter).await?, feed))
}

/// Why a sync left the games as they were.
enum Undone {
    Stopped(Counts, String),
    Failed(String),
}

impl From<sqlx::Error> for Undone {
    // The database's message is dropped: it can quote a feed's values
    fn from(_: sqlx::Error) -> Self {
        Undone::Failed("the games could not be written".to_string())
    }
}

/// Changes the games and writes the run in `transaction`, which the caller
/// commits, or undoes when this does not get that far.
async fn apply(
    transaction: &mut PgConnection,
    season: &Season,
    source: &Source,
    feed: impl Future<Output = Result<Vec<u8>, String>>,
    by: By,
    (now, clock): (DateTime<Utc>, Instant),
) -> Result<Run, Undone> {
    let games = read(season, source, feed, now)
        .await
        .map_err(Undone::Failed)?;
    let changes = compare(&mut *transaction, season, &games).await?;
    if let Some(why) = changes.stop(&games).filter(|_| !by.confirmed) {
        return Err(Undone::Stopped(changes.counts(), why));
    }
    let deleted: Vec<i64> = changes.deleted.iter().map(|stored| stored.id).collect();
    repo::delete_games(transaction, &deleted).await?;
    let kept = [&changes.updated, &changes.cancelled, &changes.unchanged];
    for stored in kept.into_iter().flatten() {
        let (id, game) = (stored.id, &stored.game);
        repo::update_game(transaction, id, source.kind(), game, now).await?;
    }
    for game in &changes.added {
        repo::insert_game(transaction, season.id, source.kind(), game, now).await?;
    }
    let ended = (Outcome::Ok, changes.counts(), None);
    let times = (now, finished(now, clock));
    let run = repo::insert_run(&mut *transaction, season.id, by, times, ended).await?;
    Ok(run)
}

#[cfg(test)]
mod tests;
