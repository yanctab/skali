//! The commands of the `teams` module: `skali teams ...`.

use skali_module_api::clap::{ArgMatches, Command};
use skali_module_api::{CommandResult, Ctx};

use crate::sync;

/// `skali teams sync`.
pub fn sync_command() -> Command {
    Command::new("sync").about("Import the teams on the club's team list")
}

pub async fn sync(ctx: Ctx, _matches: ArgMatches) -> CommandResult {
    let changes = sync::sync(ctx.db()).await?;
    Ok(format!(
        "{} added, {} updated",
        changes.added, changes.updated
    ))
}
