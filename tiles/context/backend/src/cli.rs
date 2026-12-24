//! The commands of the `context` module: `skali context ...`.

use chrono::{DateTime, Utc};
use skali_module_api::clap::{value_parser, Arg, ArgAction, ArgMatches, Command};
use skali_module_api::{serde_json, CommandResult, Ctx};

use crate::crawl::{self, Counts, Options};
use crate::run::{self, Run};
use crate::search::{self, Hit};
use crate::status::{self, Status};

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
        .arg(
            Arg::new("section")
                .long("section")
                .value_name("NAME")
                .help("Fetch only the pages of this section"),
        )
        .arg(
            Arg::new("dry-run")
                .long("dry-run")
                .action(ArgAction::SetTrue)
                .help("Only list what would be fetched"),
        )
        .arg(
            Arg::new("json")
                .long("json")
                .action(ArgAction::SetTrue)
                .help("Print the result as JSON"),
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
        section: matches.get_one::<String>("section").cloned(),
        dry_run: matches.get_flag("dry-run"),
    };
    // Progress goes to stderr, so that stdout holds the result only
    let by = ctx.actor().user().map(|user| user.id);
    let counts = crawl::crawl(ctx.db(), by, &options, |line| eprintln!("{line}")).await?;
    if matches.get_flag("json") {
        return serde_json::to_string(&counts).map_err(|error| error.to_string());
    }
    Ok(said(&counts))
}

/// `skali context status`.
pub fn status_command() -> Command {
    Command::new("status")
        .about("Show the last crawl and how the library stands")
        .arg(
            Arg::new("json")
                .long("json")
                .action(ArgAction::SetTrue)
                .help("Print the result as JSON"),
        )
}

pub async fn status(ctx: Ctx, matches: ArgMatches) -> CommandResult {
    let mut status = status::status(ctx.db()).await?;
    if matches.get_flag("json") {
        return serde_json::to_string(&status).map_err(|error| error.to_string());
    }
    if let Some(last_run) = &mut status.last_run {
        run::name_starters(&ctx, std::slice::from_mut(last_run))
            .await
            .map_err(|_| "could not read who started the run")?;
    }
    Ok(shown(&status))
}

fn at(time: DateTime<Utc>) -> String {
    time.format("%Y-%m-%d %H:%M UTC").to_string()
}

fn last(run: &Run) -> Vec<String> {
    let mut how = format!("last run: {}, started {}", run.status, at(run.started));
    if let Some(ended) = run.ended {
        how.push_str(&format!(", ended {}", at(ended)));
    }
    how.push_str(&match &run.started_by_name {
        Some(name) => format!(", by {name}"),
        None => ", by the system".to_string(),
    });
    let counted = format!(
        "{} new, {} changed, {} unchanged, {} removed, {} errors",
        run.new,
        run.changed,
        run.unchanged,
        run.removed,
        run.errors.len()
    );
    let errors = run.errors.iter().map(|error| format!("error: {error}"));
    [how, counted].into_iter().chain(errors).collect()
}

fn shown(status: &Status) -> String {
    let mut lines = match &status.last_run {
        Some(run) => last(run),
        None => vec!["no run yet".to_string()],
    };
    lines.extend(status.sections.iter().map(|section| {
        let oldest = section
            .oldest_fetch
            .map(|time| format!(", oldest fetched {}", at(time)))
            .unwrap_or_default();
        format!(
            "{}: {} pages{oldest}, {} due",
            section.name, section.pages, section.due
        )
    }));
    lines.join("\n")
}

fn said(counts: &Counts) -> String {
    let mut lines: Vec<String> = match &counts.would_fetch {
        Some(planned) => planned
            .iter()
            .map(|page| format!("{}: {}", page.section, page.path))
            .chain([format!("{} pages would be fetched", planned.len())])
            .collect(),
        None => vec![format!(
            "{} new, {} changed, {} unchanged, {} removed, {} errors",
            counts.new,
            counts.changed,
            counts.unchanged,
            counts.removed,
            counts.errors.len()
        )],
    };
    lines.extend(counts.errors.iter().map(|error| format!("error: {error}")));
    if counts.limit_reached {
        lines.push("the page limit was reached: run again to carry on".to_string());
    }
    lines.join("\n")
}

/// `skali context search`.
pub fn search_command() -> Command {
    Command::new("search")
        .about("Search the library")
        .arg(Arg::new("query").required(true).value_name("QUERY"))
        .arg(
            Arg::new("section")
                .long("section")
                .value_name("NAME")
                .help("Search only the pages of this section"),
        )
        .arg(
            Arg::new("max")
                .long("max")
                .value_name("N")
                .value_parser(value_parser!(u32).range(1..))
                .help("Give at most this many hits: 8 unless said, at most 20"),
        )
        .arg(
            Arg::new("json")
                .long("json")
                .action(ArgAction::SetTrue)
                .help("Print the hits as JSON"),
        )
}

pub async fn search(ctx: Ctx, matches: ArgMatches) -> CommandResult {
    let query = matches
        .get_one::<String>("query")
        .map_or("", String::as_str);
    let section = matches.get_one::<String>("section").map(String::as_str);
    let max = matches.get_one::<u32>("max").copied();
    let hits = search::search(ctx.db(), query, section, max)
        .await
        .map_err(|error| error.to_string())?;
    if matches.get_flag("json") {
        return serde_json::to_string(&hits).map_err(|error| error.to_string());
    }
    Ok(listed(&hits))
}

/// The hits for a reader, a blank line between them.
fn listed(hits: &[Hit]) -> String {
    if hits.is_empty() {
        return "no hits".to_string();
    }
    let hits: Vec<String> = hits.iter().map(written).collect();
    hits.join("\n\n")
}

fn written(hit: &Hit) -> String {
    let mut path = vec![hit.title.as_str()];
    path.extend(hit.heading_path.iter().map(String::as_str));
    // An uploaded document may be published nowhere
    let url = if hit.url.is_empty() {
        String::new()
    } else {
        format!("{}\n", hit.url)
    };
    format!(
        "{} (page {}{})\n{url}{} {}, changed {}\n{}",
        path.join(" > "),
        hit.page_id,
        if hit.stale { ", stale" } else { "" },
        if hit.uploaded { "uploaded" } else { "fetched" },
        hit.fetched.format("%Y-%m-%d"),
        hit.changed.format("%Y-%m-%d"),
        hit.extract
    )
}
