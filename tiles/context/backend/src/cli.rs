//! The commands of the `context` module: `skali context ...`.

use skali_module_api::clap::{value_parser, Arg, ArgAction, ArgMatches, Command};
use skali_module_api::{CommandResult, Ctx};

use crate::crawl::{self, Counts, Options};

/// `skali context crawl`.
pub fn crawl_command() -> Command {
    Command::new("crawl")
        .about("Fetch the Svenskalag site into the library")
        .arg(
            Arg::new("page")
                .long("page")
                .value_name("PATH")
                .action(ArgAction::Append)
                .help("Fetch only the page at this path, like /sida/1; repeat it for more"),
        )
        .arg(
            Arg::new("all")
                .long("all")
                .action(ArgAction::SetTrue)
                .help("Fetch every page, whether its interval has run out or not"),
        )
        .arg(
            Arg::new("max")
                .long("max")
                .value_name("N")
                .value_parser(value_parser!(u32).range(1..))
                .help("Fetch at most this many pages, in place of the source's limit"),
        )
}

pub async fn crawl(ctx: Ctx, matches: ArgMatches) -> CommandResult {
    let options = Options {
        pages: matches
            .get_many::<String>("page")
            .unwrap_or_default()
            .cloned()
            .collect(),
        all: matches.get_flag("all"),
        max: matches.get_one::<u32>("max").copied(),
    };
    // Progress goes to stderr, so that stdout holds the result only
    let counts = crawl::crawl(ctx.db(), &options, |line| eprintln!("{line}")).await?;
    Ok(said(&counts))
}

fn said(counts: &Counts) -> String {
    let mut lines = vec![format!(
        "{} new, {} changed, {} unchanged, {} removed, {} errors",
        counts.new,
        counts.changed,
        counts.unchanged,
        counts.removed,
        counts.errors.len()
    )];
    lines.extend(counts.errors.iter().map(|error| format!("error: {error}")));
    if counts.limit_reached {
        lines.push("the page limit was reached: run again to carry on".to_string());
    }
    lines.join("\n")
}
