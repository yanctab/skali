//! What `skali tick` does for the library: a crawl of what is due.

use skali_module_api::{Ctx, TickResult};

use crate::crawl::{self, NotStarted, Options};
use crate::repo;

/// The module's tick: a crawl like `skali context crawl`, started by skali
/// itself. Without a source there is nothing to do.
///
/// A run that fails is in the run history and is no error here; one that
/// cannot be recorded is, as nothing else would show it.
pub async fn run(ctx: Ctx) -> TickResult {
    if repo::load(ctx.db())
        .await
        .map_err(|_| "could not read the source")?
        .is_none()
    {
        return Ok(());
    }
    let options = Options {
        pages: Vec::new(),
        all: false,
        max: None,
        section: None,
        dry_run: false,
    };
    let started = match crawl::start(ctx.db(), None, &options).await {
        Ok(started) => started,
        Err(NotStarted::AlreadyRunning) => {
            tracing::warn!("not crawled: a crawl is already running");
            return Ok(());
        }
        Err(NotStarted::Refused(why)) => return Err(why),
    };
    if let Err(error) = started.go(ctx.db(), &options, |_| {}).await? {
        tracing::warn!(%error, "the scheduled crawl failed");
    }
    Ok(())
}
