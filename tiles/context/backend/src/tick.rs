//! What `skali tick` does for the library: a crawl of what is due.

use skali_module_api::{Ctx, TickResult};

use crate::crawl::{self, Options};
use crate::repo;

/// The module's tick: a crawl like `skali context crawl`, started by skali
/// itself. Without a source there is nothing to do.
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
    crawl::crawl(ctx.db(), None, &options, |_| {}).await?;
    Ok(())
}
