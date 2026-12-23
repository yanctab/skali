//! A sync: what a feed changes of a season's stored games, and the one
//! function every kind of sync goes through.

use std::collections::{HashMap, HashSet};
use std::future::Future;

use chrono::{DateTime, Utc};
use skali_module_api::serde::Serialize;
use skali_module_api::sqlx::{self, PgPool};

use crate::games::{list_games, Filter, Stored};
use crate::repo;
use crate::season::Season;
use crate::source::{Game, Games, Status};

/// Who or what started a sync.
#[derive(Debug, Clone, Copy)]
pub enum Trigger {
    Cli,
}

impl Trigger {
    pub fn as_str(self) -> &'static str {
        match self {
            Trigger::Cli => "cli",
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
#[derive(Debug, Default)]
pub struct Changes {
    pub added: Vec<Game>,
    /// As they are to be; so with the two below.
    pub updated: Vec<Stored>,
    pub cancelled: Vec<Stored>,
    pub unchanged: Vec<Stored>,
    pub deleted: Vec<Stored>,
    /// How many games were stored on the days of the window.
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
    for Stored { id, game: old } in stored {
        let in_window = (feed.from..=feed.to).contains(&old.starts_at.date_naive());
        changes.in_window += usize::from(in_window);
        let Some(new) = in_feed.remove(old.source_ref.as_str()) else {
            if in_window && !unread.contains(old.source_ref.as_str()) {
                changes.deleted.push(Stored { id, game: old });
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
    /// The feed could not be read.
    Feed(String),
    Database,
}

impl From<sqlx::Error> for SyncError {
    // The database's message is dropped: it can quote a feed's values
    fn from(_: sqlx::Error) -> Self {
        SyncError::Database
    }
}

/// Brings the stored games of a season up to date with its source, and
/// writes the run to the log. `feed` gives the feed, or why it cannot be had.
pub async fn sync(
    db: &PgPool,
    season: &Season,
    feed: impl Future<Output = Result<Vec<u8>, String>>,
    by: By,
    now: DateTime<Utc>,
) -> Result<Run, SyncError> {
    let source = season.source.as_ref().ok_or(SyncError::NoSource)?;
    let feed = feed.await.map_err(SyncError::Feed)?;
    let games = source
        .games(&feed, (season.starts_on, season.ends_on), now)
        .map_err(|_| SyncError::Feed("the feed could not be read".to_string()))?;
    let mut transaction = db.begin().await?;
    let filter = Filter {
        season: Some(season.id),
        ..Filter::default()
    };
    let changes = changes(list_games(&mut *transaction, &filter).await?, &games);
    if let Some(why) = changes.stop(&games).filter(|_| !by.confirmed) {
        transaction.rollback().await?;
        let ended = (Outcome::Stopped, changes.counts(), Some(why.as_str()));
        return Ok(repo::insert_run(db, season.id, by, (now, now), ended).await?);
    }
    let deleted: Vec<i64> = changes.deleted.iter().map(|stored| stored.id).collect();
    repo::delete_games(&mut transaction, &deleted).await?;
    let kept = [&changes.updated, &changes.cancelled, &changes.unchanged];
    for stored in kept.into_iter().flatten() {
        repo::update_game(
            &mut transaction,
            stored.id,
            source.kind(),
            &stored.game,
            now,
        )
        .await?;
    }
    for game in &changes.added {
        repo::insert_game(&mut transaction, season.id, source.kind(), game, now).await?;
    }
    // The run is written with the changes: neither is stored without the other
    let run = repo::insert_run(
        &mut *transaction,
        season.id,
        by,
        (now, now),
        (Outcome::Ok, changes.counts(), None),
    )
    .await?;
    transaction.commit().await?;
    Ok(run)
}

#[cfg(test)]
mod tests;
