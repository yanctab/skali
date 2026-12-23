//! The commands of the `context` module: `skali context ...`.

use skali_module_api::clap::{Arg, ArgAction, ArgMatches, Command};
use skali_module_api::{CommandResult, Ctx};

use crate::crawl;

/// `skali context crawl`.
pub fn crawl_command() -> Command {
    Command::new("crawl")
        .about("Fetch pages of the Svenskalag site into the library")
        .arg(
            Arg::new("page")
                .long("page")
                .value_name("PATH")
                .required(true)
                .action(ArgAction::Append)
                .help("The page's path, like /sida/1; repeat it for more"),
        )
}

pub async fn crawl(ctx: Ctx, matches: ArgMatches) -> CommandResult {
    let paths: Vec<String> = matches
        .get_many::<String>("page")
        .unwrap_or_default()
        .cloned()
        .collect();
    // Progress goes to stderr, so that stdout holds the result only
    crawl::pages(ctx.db(), &paths, |line| eprintln!("{line}")).await
}
