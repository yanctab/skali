//! What `skali tick` does for the calendar: the daily sync of the sources
//! and the weekly mail of the weekend post.

use std::future::Future;

use chrono::{DateTime, Utc};
use skali_module_api::{Ctx, TickResult};

use crate::api;
use crate::post::mail;
use crate::source::SourceRecord;
use crate::sync::{self, By, SyncError, Trigger};
use crate::why::Why;
use crate::{pairs, review, zone};

/// The module's tick: every source that syncs daily, its calendar fetched,
/// the requests that are over closed, and the weekend post mailed when it is
/// due.
pub async fn run(ctx: Ctx) -> TickResult {
    run_due(&ctx, Utc::now(), api::fetched).await
}

/// Syncs every source with `sync_daily` on, at `now`. `feed_of` gives a
/// source's feed, or why it cannot be had.
///
/// A sync that fails or stops is in the run log and is no error here; only
/// one the database refused is, as nothing else would show it.
pub async fn run_due<F>(
    ctx: &Ctx,
    now: DateTime<Utc>,
    feed_of: impl Fn(&SourceRecord) -> F,
) -> TickResult
where
    F: Future<Output = Result<Vec<u8>, Why>>,
{
    let by = By {
        trigger: Trigger::Schedule,
        actor: None,
        confirmed: false,
    };
    let mut unsynced = Vec::new();
    let mut syncing_elsewhere = false;
    let mut daily = sources(ctx).await?;
    daily.retain(|source| source.sync_daily);
    // The mail below still goes out: it needs no team
    if !daily.is_empty() && !teams_set_up(ctx).await? {
        tracing::warn!("not synced: set up and sync the teams first");
        daily.clear();
    }
    for listed in daily {
        // Read anew: the syncs before this one can have taken minutes, and
        // the source may have been changed since
        let now_there = sources(ctx).await?;
        let Some(source) = now_there
            .into_iter()
            .find(|source| source.id == listed.id && source.sync_daily)
        else {
            continue;
        };
        let name = source.name.as_str();
        match sync::sync(ctx.db(), &source, feed_of(&source), by, now, zone::of(ctx)).await {
            Ok(run) => {
                let result = run.result.as_str();
                let skipped = run.skipped.len();
                tracing::info!(source = name, result, skipped, "scheduled sync");
            }
            // Deleted since it was read: nothing is left to do
            Err(SyncError::SourceUnknown) => {}
            Err(SyncError::AlreadyRunning) => {
                tracing::warn!(source = name, "not synced: a sync is already running");
                syncing_elsewhere = true;
            }
            Err(SyncError::Database | SyncError::Feed(_)) => {
                tracing::error!(
                    source = name,
                    "not synced: the database could not be written"
                );
                unsynced.push(source.name);
            }
        }
    }
    // After the syncs, so that the post has what they brought. What a sync
    // running elsewhere brings is not there yet, so the mail, which decides
    // once whether the weekend has games, is left to a later tick
    if !syncing_elsewhere {
        // A moved game may still be at its old time while a sync runs
        review::end(ctx, now)
            .await
            .map_err(|_| "could not end the requests".to_string())?;
        mail::scheduled(ctx, now, |mail| async move { ctx.mail().send(mail).await }).await?;
    }
    if unsynced.is_empty() {
        Ok(())
    } else {
        Err(format!("could not sync {}", unsynced.join(", ")))
    }
}

async fn teams_set_up(ctx: &Ctx) -> Result<bool, String> {
    pairs::teams_set_up(ctx)
        .await
        .map_err(|_| "could not read the teams".to_string())
}

async fn sources(ctx: &Ctx) -> Result<Vec<SourceRecord>, String> {
    api::sources(ctx)
        .await
        .map_err(|_| "could not read the sources".to_string())
}

#[cfg(test)]
mod tests;
