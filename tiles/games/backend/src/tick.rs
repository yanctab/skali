//! What `skali tick` does for the games: the syncs that are planned.

use std::future::Future;

use chrono::{DateTime, NaiveDate, Utc};
use skali_module_api::{Ctx, TickResult};

use crate::api::{self, timezone_of};
use crate::season::{Season, SyncStatus};
use crate::sync::{self, SyncError};

/// The module's tick: what is due now, each calendar fetched.
pub async fn run(ctx: Ctx) -> TickResult {
    run_due(&ctx, Utc::now(), api::fetched).await
}

/// Syncs every season that has a date due at `now`, the latest season
/// first. `feed_of` gives a season's feed, or why it cannot be had.
///
/// A sync that fails or stops is in the run log and is no error here. One
/// that leaves no run leaves its dates as they are, for the next tick; only
/// one the database refused is an error, as nothing else would show it.
pub async fn run_due<F>(ctx: &Ctx, now: DateTime<Utc>, feed_of: impl Fn(&Season) -> F) -> TickResult
where
    F: Future<Output = Result<Vec<u8>, String>>,
{
    let mut unsynced = Vec::new();
    for listed in seasons(ctx).await? {
        // Read anew: the syncs before this one can have taken minutes, and
        // its dates are those that are due as its own sync begins
        let now_there = seasons(ctx).await?;
        let Some(season) = now_there.into_iter().find(|season| season.id == listed.id) else {
            continue;
        };
        let due = due(&season, now);
        if due.is_empty() {
            continue;
        }
        let name = season.name.as_str();
        match sync::scheduled(ctx.db(), &season, feed_of(&season), &due, now).await {
            Ok(run) => {
                let result = run.result.as_str();
                tracing::info!(season = name, result, "scheduled sync");
            }
            // Deleted since it was read: nothing is left to do
            Err(SyncError::SeasonUnknown) => {}
            Err(SyncError::NoSource) => {
                tracing::warn!(season = name, "not synced: the season has no source");
            }
            Err(SyncError::AlreadyRunning) => {
                tracing::warn!(season = name, "not synced: a sync is already running");
            }
            Err(SyncError::Database | SyncError::Feed(_)) => {
                tracing::error!(
                    season = name,
                    "not synced: the database could not be written"
                );
                unsynced.push(season.name);
            }
        }
    }
    if unsynced.is_empty() {
        Ok(())
    } else {
        Err(format!("could not sync {}", unsynced.join(", ")))
    }
}

async fn seasons(ctx: &Ctx) -> Result<Vec<Season>, String> {
    api::seasons(ctx)
        .await
        .map_err(|_| "could not read the seasons".to_string())
}

/// The dates of a season that are to be synced at `now`: those not done that
/// are today or past, today being the date in the source's timezone.
fn due(season: &Season, now: DateTime<Utc>) -> Vec<NaiveDate> {
    let today = now.with_timezone(&timezone_of(season)).date_naive();
    season
        .sync_dates
        .iter()
        .filter(|planned| planned.status != SyncStatus::Done && planned.date <= today)
        .map(|planned| planned.date)
        .collect()
}

#[cfg(test)]
mod tests;
