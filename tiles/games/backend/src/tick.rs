//! What `skali tick` does for the games: the syncs that are planned.

use std::future::Future;

use chrono::{DateTime, NaiveDate, Utc};
use skali_module_api::{Ctx, TickResult};

use crate::api::{self, timezone_of};
use crate::season::{Season, SyncStatus};
use crate::sync::{self, By, Trigger};

/// The module's tick: what is due now, each calendar fetched.
pub async fn run(ctx: Ctx) -> TickResult {
    run_due(&ctx, Utc::now(), api::fetched).await
}

/// Syncs every season that has a date due at `now`. `feed_of` gives a
/// season's feed, or why it cannot be had.
pub async fn run_due<F>(ctx: &Ctx, now: DateTime<Utc>, feed_of: impl Fn(&Season) -> F) -> TickResult
where
    F: Future<Output = Result<Vec<u8>, String>>,
{
    let seasons = api::seasons(ctx)
        .await
        .map_err(|_| "could not read the seasons")?;
    for season in seasons {
        if due(&season, now).is_empty() {
            continue;
        }
        let by = By {
            trigger: Trigger::Schedule,
            actor: None,
            confirmed: false,
        };
        let _ = sync::sync(ctx.db(), &season, feed_of(&season), by, now).await;
    }
    Ok(())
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
