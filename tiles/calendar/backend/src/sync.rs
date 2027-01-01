//! A sync: what a feed changes of a source's stored events, and the one
//! function every kind of sync goes through.

use std::collections::{HashMap, HashSet};
use std::future::Future;
use std::time::Instant;

use chrono::{DateTime, Utc};
use chrono_tz::Tz;
use skali_module_api::serde::Serialize;
use skali_module_api::sqlx::{self, Connection, PgConnection, PgExecutor, PgPool};

use crate::repo::{self, Stored};
use crate::review;
use crate::source::{Event, Feed, Skipped, SourceRecord, Status};
use crate::why::Why;

/// Who or what started a sync.
#[derive(Debug, Clone, Copy)]
pub enum Trigger {
    /// The button Sync now.
    Manual,
    Cli,
    /// The daily sync of `skali tick`.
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
    /// The user has said that many events may be deleted.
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

/// How many events a sync changes.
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
    /// Why it changed nothing, in English.
    pub error: Option<String>,
    /// The same as a code; none for a run from before it was kept.
    pub why: Option<Why>,
    /// The events of the feed that could not be read.
    pub skipped: Vec<Skipped>,
}

/// What a feed changes of the stored events.
#[derive(Debug, Default, Serialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Changes {
    pub added: Vec<Event>,
    /// As they are to be; so with the two below.
    pub updated: Vec<Stored>,
    pub cancelled: Vec<Stored>,
    #[serde(skip)]
    pub unchanged: Vec<Stored>,
    pub deleted: Vec<Stored>,
    /// How many events were stored on the days of the window.
    #[serde(skip)]
    pub in_window: usize,
}

impl Changes {
    pub fn counts(&self) -> Counts {
        let count = |events: usize| i32::try_from(events).unwrap_or(i32::MAX);
        Counts {
            added: count(self.added.len()),
            updated: count(self.updated.len()),
            cancelled: count(self.cancelled.len()),
            deleted: count(self.deleted.len()),
        }
    }

    /// Why a sync may not make these changes unconfirmed, when it may not:
    /// it would delete more than half of the events stored in the window.
    pub fn stop(&self, feed: &Feed) -> Option<Why> {
        (self.deleted.len() * 2 > self.in_window).then_some(Why::WouldDelete {
            deleted: self.deleted.len(),
            stored: self.in_window,
            from: feed.from,
        })
    }
}

/// What the events of a feed, which are those in its window, change of the
/// imported events of its source.
///
/// An event is known by its source id, also when what is stored of it is from
/// before the window. Only a stored event in the window can be deleted.
pub fn changes(stored: Vec<Stored>, feed: &Feed) -> Changes {
    let mut in_feed: HashMap<&str, &Event> = feed
        .events
        .iter()
        .map(|event| (event.source_ref.as_str(), event))
        .collect();
    let mut changes = Changes::default();
    // Events that are there but cannot be read: a stored one of them stays
    let unread: HashSet<&str> = feed
        .skipped
        .iter()
        .map(|skipped| skipped.source_ref.as_str())
        .collect();
    for Stored { id, event: old } in stored {
        let in_window = old.starts_at.date_naive() >= feed.from;
        changes.in_window += usize::from(in_window);
        let Some(new) = in_feed.remove(old.source_ref.as_str()) else {
            if in_window && !unread.contains(old.source_ref.as_str()) {
                changes.deleted.push(Stored { id, event: old });
            }
            continue;
        };
        let mut new = new.clone();
        new.keep_mark(&old);
        let cancels = new.status == Status::Cancelled && old.status != Status::Cancelled;
        let list = if cancels {
            &mut changes.cancelled
        } else if new != old {
            &mut changes.updated
        } else {
            &mut changes.unchanged
        };
        list.push(Stored { id, event: new });
    }
    // In the order of the feed
    changes.added = feed
        .events
        .iter()
        .filter(|event| in_feed.contains_key(event.source_ref.as_str()))
        .cloned()
        .collect();
    changes
}

/// Why there is no run.
#[derive(Debug)]
pub enum SyncError {
    /// The source was deleted after it was read.
    SourceUnknown,
    /// Another sync of the source is running.
    AlreadyRunning,
    /// The feed of a dry run could not be read.
    Feed(String),
    /// The log could not be written, or the database could not be reached.
    /// No event has changed.
    Database,
}

/// Brings the imported events of a source up to date with its feed, and
/// writes the run to the log. `feed` gives the feed, or why it cannot be had.
///
/// One sync of a source runs at a time: a second one is refused, reads no
/// feed and leaves no run. So is one of a source that has been deleted.
///
/// The events change in one transaction, together with the run that says so.
/// A run that changes none is written once its changes are undone, back to a
/// savepoint: the lock stays, so the source is not deleted before the run is
/// in.
pub async fn sync(
    db: &PgPool,
    source: &SourceRecord,
    feed: impl Future<Output = Result<Vec<u8>, Why>>,
    by: By,
    now: DateTime<Utc>,
    timezone: Tz,
) -> Result<Run, SyncError> {
    let clock = Instant::now();
    let not_written = |_: sqlx::Error| SyncError::Database;
    // Taken before the feed is read, and gone with the transaction, however
    // that ends
    let mut transaction = db.begin().await.map_err(not_written)?;
    if !repo::lock_sync(&mut transaction, source.id)
        .await
        .map_err(not_written)?
    {
        return Err(SyncError::AlreadyRunning);
    }
    // Looked for under the lock: a deletion holds it too
    if !repo::source_exists(&mut transaction, source.id)
        .await
        .map_err(not_written)?
    {
        return Err(SyncError::SourceUnknown);
    }
    let times = (now, clock);
    let mut events = transaction.begin().await.map_err(not_written)?;
    let done = match apply(&mut events, source, feed, by, times, timezone).await {
        Ok(run) => events.commit().await.map(|()| run).map_err(Undone::from),
        Err(undone) => {
            // Undone before the run that says so is written. Should this
            // fail, so does that write, and nothing is committed
            events.rollback().await.map_err(not_written)?;
            Err(undone)
        }
    };
    let run = match done {
        Ok(run) => run,
        Err(undone) => {
            let (outcome, counts, skipped, error) = match undone {
                Undone::Stopped(counts, skipped, why) => (Outcome::Stopped, counts, skipped, why),
                Undone::Failed(why) => (Outcome::Failed, Counts::default(), Vec::new(), why),
            };
            let ended = (outcome, counts, skipped.as_slice(), Some(error));
            let times = (now, finished(now, clock));
            repo::insert_run(&mut *transaction, source.id, by, times, ended)
                .await
                .map_err(not_written)?
        }
    };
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
    pub feed: Feed,
    #[serde(flatten)]
    pub changes: Changes,
    /// Why the sync would stop, when it would.
    pub would_stop: Option<String>,
}

/// What [`sync`] would change. It takes no lock and writes nothing.
pub async fn preview(
    db: &PgPool,
    source: &SourceRecord,
    feed: impl Future<Output = Result<Vec<u8>, Why>>,
    confirmed: bool,
    now: DateTime<Utc>,
    timezone: Tz,
) -> Result<Preview, SyncError> {
    let events = read(source, feed, now, timezone)
        .await
        .map_err(|why| SyncError::Feed(why.to_string()))?;
    let changes = compare(db, source, &events, timezone)
        .await
        .map_err(|_| SyncError::Database)?;
    let would_stop = changes.stop(&events).filter(|_| !confirmed);
    let would_stop = would_stop.map(|why| why.to_string());
    Ok(Preview {
        feed: events,
        changes,
        would_stop,
    })
}

/// The events of the source's feed in the window at `now`.
async fn read(
    source: &SourceRecord,
    feed: impl Future<Output = Result<Vec<u8>, Why>>,
    now: DateTime<Utc>,
    timezone: Tz,
) -> Result<Feed, Why> {
    let feed = feed.await?;
    Ok(source.source.events(&feed, now, timezone)?)
}

/// What the feed's events change of those stored for the source.
async fn compare(
    db: impl PgExecutor<'_>,
    source: &SourceRecord,
    feed: &Feed,
    timezone: Tz,
) -> Result<Changes, sqlx::Error> {
    // In the timezone in which the feed's days are told
    let stored = repo::imported_events(db, source.id, timezone).await?;
    Ok(changes(stored, feed))
}

/// Why a sync left the events as they were.
enum Undone {
    Stopped(Counts, Vec<Skipped>, Why),
    Failed(Why),
}

impl From<sqlx::Error> for Undone {
    // The database's message is dropped: it can quote a feed's values
    fn from(_: sqlx::Error) -> Self {
        Undone::Failed(Why::NotWritten)
    }
}

/// Changes the events and writes the run in `transaction`, which the caller
/// commits, or undoes when this does not get that far.
async fn apply(
    transaction: &mut PgConnection,
    source: &SourceRecord,
    feed: impl Future<Output = Result<Vec<u8>, Why>>,
    by: By,
    (now, clock): (DateTime<Utc>, Instant),
    timezone: Tz,
) -> Result<Run, Undone> {
    let events = read(source, feed, now, timezone)
        .await
        .map_err(Undone::Failed)?;
    // A mark made while this runs waits, and is not written over
    repo::lock_events(transaction, source.id).await?;
    let changes = compare(&mut *transaction, source, &events, timezone).await?;
    if let Some(why) = changes.stop(&events).filter(|_| !by.confirmed) {
        return Err(Undone::Stopped(changes.counts(), events.skipped, why));
    }
    let ids = |stored: &[Stored]| stored.iter().map(|stored| stored.id).collect::<Vec<_>>();
    review::mark_gone(transaction, &ids(&changes.deleted)).await?;
    repo::delete_events(transaction, &ids(&changes.deleted)).await?;
    for stored in changes.updated.iter().chain(&changes.cancelled) {
        let starts_at = stored.event.starts_at.with_timezone(&Utc);
        review::mark_moved(transaction, stored.id, starts_at).await?;
        repo::update_event(transaction, stored.id, &stored.event, now).await?;
    }
    repo::touch_events(transaction, &ids(&changes.unchanged), now).await?;
    let origin = source.source.kind();
    for event in &changes.added {
        repo::insert_event(transaction, source.id, origin, event, now).await?;
    }
    repo::colour_new_teams(transaction).await?;
    let ended = (
        Outcome::Ok,
        changes.counts(),
        events.skipped.as_slice(),
        None,
    );
    let times = (now, finished(now, clock));
    let run = repo::insert_run(&mut *transaction, source.id, by, times, ended).await?;
    Ok(run)
}

#[cfg(test)]
mod tests;
