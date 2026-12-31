//! The commands of the `calendar` module: `skali calendar ...`. They call the
//! same functions as the routes.

use std::fmt::Write;

use chrono::DateTime;
use chrono_tz::Tz;
use skali_module_api::clap::{value_parser, Arg, ArgAction, ArgMatches, Command};
use skali_module_api::serde::Serialize;
use skali_module_api::serde_json::{self, json};
use skali_module_api::{CommandResult, Ctx};

use crate::api::{self, RemoveError, SaveError, SourceInput, SyncSourceError};
use crate::manual;
use crate::pairs;
use crate::repo::Stored;
use crate::source::{
    default_practice_words, Event, Invalid, Kind, Reason, Skipped, Source, SourceRecord, Status,
    Svenskalag,
};
use crate::sync::{Outcome, Preview, Run, SyncError, Trigger};
use crate::why::Why;

fn flag(name: &'static str, help: &'static str) -> Arg {
    Arg::new(name)
        .long(name)
        .action(ArgAction::SetTrue)
        .help(help)
}

/// Takes what fits nowhere else, which clap would otherwise print: what was
/// typed is repeated in no message, as it can carry a private key.
fn extra() -> Arg {
    Arg::new("extra")
        .hide(true)
        .num_args(1..)
        .allow_hyphen_values(true)
}

fn name_arg() -> Arg {
    Arg::new("name").required(true).help("The source's name")
}

/// `skali calendar sync <source>`.
pub fn sync_command() -> Command {
    Command::new("sync")
        .about("Bring a source's stored events up to date")
        .arg(name_arg())
        .arg(
            Arg::new("file")
                .long("file")
                .value_parser(value_parser!(std::path::PathBuf))
                .allow_hyphen_values(true)
                .help("A saved calendar file to read instead of fetching the calendar"),
        )
        .arg(flag("dry-run", "Write nothing"))
        .arg(flag(
            "confirm",
            "Delete events also when it is more than half of those stored in the window",
        ))
        .arg(flag("json", "Print JSON"))
        .arg(extra())
}

/// Syncs a source; with `--dry-run` it only prints what that would change.
pub async fn sync(ctx: Ctx, matches: ArgMatches) -> CommandResult {
    if matches.contains_id("extra") {
        return Err("sync takes one source and its options; see --help".to_string());
    }
    let source = named(&ctx, &matches).await?;
    let set_up = pairs::teams_set_up(&ctx).await;
    if !set_up.map_err(|_| "could not read the teams".to_string())? {
        return Err("set up and sync the teams first, in the teams settings".to_string());
    }
    let file = matches.get_one::<std::path::PathBuf>("file");
    let fetched = api::fetched(&source);
    // Read or fetched only once the sync asks for it. The path is not
    // repeated: it may be the feed's address
    let feed = async {
        match file {
            Some(file) => std::fs::read(file).map_err(|error| Why::FileNotRead {
                kind: Some(error.kind()),
            }),
            None => fetched.await,
        }
    };
    let confirmed = matches.get_flag("confirm");
    let as_json = matches.get_flag("json");
    if !matches.get_flag("dry-run") {
        let run = api::sync_source(&ctx, &source, Trigger::Cli, feed, confirmed)
            .await
            .map_err(|error| match error {
                SyncSourceError::Sync(error) => sync_refused(error),
                SyncSourceError::NotAudited => {
                    "the sync is logged, but the audit log could not be written".to_string()
                }
            })?;
        return synced(&source.name, &run, as_json);
    }
    let preview = api::preview_sync(&ctx, &source, feed, confirmed)
        .await
        .map_err(sync_refused)?;
    if as_json {
        let printed = NamedPreview {
            source: &source.name,
            preview: &preview,
        };
        return serde_json::to_string(&printed).map_err(|error| error.to_string());
    }
    Ok(preview_text(&source.name, &preview))
}

fn sync_refused(error: SyncError) -> String {
    match error {
        SyncError::SourceUnknown => "no source has that name".to_string(),
        SyncError::AlreadyRunning => "a sync is already running".to_string(),
        SyncError::Feed(error) => error,
        SyncError::Database => "could not sync the source".to_string(),
    }
}

/// What a sync that ran says: an error when it changed nothing.
fn synced(source: &str, run: &Run, as_json: bool) -> CommandResult {
    let counts = run.counts;
    let skipped = skipped_lines(&run.skipped);
    let why = run.error.as_deref().unwrap_or_default();
    match run.result {
        Outcome::Stopped => Err(format!(
            "{source}: stopped, nothing is changed: {why}. It would add {}, update {}, \
             cancel {} and delete {}. Run it with --confirm if that is right.{skipped}",
            counts.added, counts.updated, counts.cancelled, counts.deleted
        )),
        Outcome::Failed => Err(format!("{source}: failed, nothing is changed: {why}")),
        Outcome::Ok if as_json => serde_json::to_string(run).map_err(|error| error.to_string()),
        Outcome::Ok => Ok(format!(
            "{source}: synced: {} added, {} updated, {} cancelled, {} deleted.{skipped}",
            counts.added, counts.updated, counts.cancelled, counts.deleted
        )),
    }
}

#[derive(Serialize)]
#[serde(crate = "skali_module_api::serde")]
struct NamedPreview<'a> {
    source: &'a str,
    #[serde(flatten)]
    preview: &'a Preview,
}

fn of(stored: &[Stored]) -> Vec<&Event> {
    stored.iter().map(|stored| &stored.event).collect()
}

fn preview_text(source: &str, preview: &Preview) -> String {
    let Preview {
        feed,
        changes,
        would_stop,
    } = preview;
    let counts = changes.counts();
    let mut text = format!(
        "{source}: a sync would add {}, update {}, cancel {} and delete {}, from {} on. \
         A dry run: nothing is written.",
        counts.added, counts.updated, counts.cancelled, counts.deleted, feed.from,
    );
    let added = changes.added.iter().collect::<Vec<_>>();
    for (heading, events) in [
        ("To add:", added),
        ("To update:", of(&changes.updated)),
        ("To cancel:", of(&changes.cancelled)),
        ("To delete:", of(&changes.deleted)),
    ] {
        if !events.is_empty() {
            let _ = write!(text, "\n{heading}");
        }
        for event in events {
            let _ = write!(text, "\n{}", event_line(event));
        }
    }
    if let Some(why) = would_stop {
        let _ = write!(
            text,
            "\nA sync would stop and change nothing: {why}. Run it with --confirm if that \
             is right."
        );
    }
    text.push_str(&skipped_lines(&feed.skipped));
    let _ = write!(
        text,
        "\nLeft out, from before the window: {}.",
        feed.outside_window
    );
    text
}

/// The events that could not be read, each with its date, title and reason;
/// empty when there are none.
fn skipped_lines(skipped: &[Skipped]) -> String {
    let mut text = String::new();
    if !skipped.is_empty() {
        text.push_str("\nSkipped:");
    }
    for skipped in skipped {
        let date = skipped.date.map(|date| date.to_string());
        let reason = match skipped.reason {
            Reason::NoStart => "no readable start",
            Reason::NoUid => "no uid",
            Reason::SameUid => "the uid of an earlier event",
            Reason::Recurring => "recurrence not understood",
        };
        let date = date.as_deref().unwrap_or("no date");
        let _ = write!(text, "\n  {date}  {}: {reason}", skipped.title);
    }
    text
}

/// Date, time, kind, team and title, then what else there is to say. Not the
/// description, which is printed nowhere.
fn event_line(event: &Event) -> String {
    let clock = |time: DateTime<Tz>| time.format("%H:%M");
    let start = event.starts_at.date_naive();
    let when = if event.all_day {
        // The end is the midnight after the last day
        match event.ends_at.date_naive().pred_opt() {
            Some(last) if last > start => format!("{start} to {last}, all day"),
            _ => format!("{start}, all day"),
        }
    } else {
        let (from, to) = (clock(event.starts_at), clock(event.ends_at));
        format!("{start} {from}-{to}")
    };
    let team = match event.team.as_str() {
        "" => "(club)",
        team => team,
    };
    let mut line = format!("{when}  {}  {team}  {}", event.kind.as_str(), event.title);
    if event.status == Status::Cancelled {
        line.push_str("  CANCELLED");
    }
    if event.gathers_at != event.starts_at {
        let _ = write!(line, ", gathers {}", clock(event.gathers_at));
    }
    if !event.venue.is_empty() {
        let _ = write!(line, ", at {}", event.venue);
    }
    line
}

/// The options that say what a source is. Every one takes what follows it,
/// whatever it starts with, so that clap has no reason to repeat a value.
fn settings(command: Command) -> Command {
    let option = |name: &'static str| Arg::new(name).long(name).allow_hyphen_values(true);
    command
        .arg(option("url").help("The calendar address: https:// or webcal://"))
        .arg(option("team-suffix").help("What the source adds to a team's name"))
        .arg(
            option("cup-word")
                .action(ArgAction::Append)
                .help("A word that marks a cup; repeat it for more"),
        )
        .arg(
            option("practice-word")
                .action(ArgAction::Append)
                .help("A word that marks a practice; repeat it for more (default: träning)"),
        )
        .arg(
            option("sync-daily")
                .value_parser(["true", "false"])
                .help("Whether skali tick syncs it (default: true)"),
        )
        .arg(extra())
}

/// `skali calendar source list|add|edit|remove`.
pub fn source_command() -> Command {
    let add = settings(Command::new("add").about("Add a source").arg(name_arg()))
        .mut_arg("url", |url| url.required(true));
    let edit = settings(
        Command::new("edit")
            .about("Change what is given of a source")
            .arg(name_arg())
            .arg(
                Arg::new("new-name")
                    .long("name")
                    .allow_hyphen_values(true)
                    .help("Its new name"),
            ),
    );
    let remove = Command::new("remove")
        .about("Delete a source with its imported events and run log, for good")
        .arg(name_arg())
        .arg(flag(
            "yes",
            "Delete; without it, only say what would be deleted",
        ));
    Command::new("source")
        .about("The sources of the calendar")
        .arg(flag("json", "Print JSON").global(true))
        .subcommand_required(true)
        .arg_required_else_help(true)
        .subcommand(Command::new("list").about("Print every source, by name"))
        .subcommand(add)
        .subcommand(edit)
        .subcommand(remove)
}

pub async fn source(ctx: Ctx, matches: ArgMatches) -> CommandResult {
    match matches.subcommand() {
        Some(("list", matches)) => list(&ctx, matches.get_flag("json")).await,
        Some(("add", matches)) => add(&ctx, matches).await,
        Some(("edit", matches)) => edit(&ctx, matches).await,
        Some(("remove", matches)) => remove(&ctx, matches).await,
        _ => Err("source takes list, add, edit or remove".to_string()),
    }
}

async fn read(ctx: &Ctx) -> Result<Vec<SourceRecord>, String> {
    api::sources(ctx)
        .await
        .map_err(|_| "could not read the sources".to_string())
}

/// The source a command names.
async fn named(ctx: &Ctx, matches: &ArgMatches) -> Result<SourceRecord, String> {
    let name = matches
        .get_one::<String>("name")
        .ok_or("the source is missing")?;
    read(ctx)
        .await?
        .into_iter()
        .find(|source| source.name == name.trim())
        .ok_or_else(|| "no source has that name".to_string())
}

async fn list(ctx: &Ctx, as_json: bool) -> CommandResult {
    let mut sources = read(ctx).await?;
    sources.iter_mut().for_each(SourceRecord::hide_address);
    if as_json {
        return Ok(json!({ "sources": sources }).to_string());
    }
    Ok(sources.iter().map(line).collect::<Vec<_>>().join("\n"))
}

fn line(source: &SourceRecord) -> String {
    let daily = if source.sync_daily {
        "syncs daily"
    } else {
        "synced by hand only"
    };
    format!(
        "{}  {}  {daily}  stored events: {}",
        source.name,
        source.source.kind(),
        source.events
    )
}

fn printed(mut source: SourceRecord, as_json: bool) -> CommandResult {
    source.hide_address();
    if as_json {
        return serde_json::to_string(&source).map_err(|error| error.to_string());
    }
    Ok(line(&source))
}

/// The source the options make of `from`: what is not given stays.
fn input(matches: &ArgMatches, name: String, from: (Svenskalag, bool)) -> SourceInput {
    let text = |id: &str| matches.get_one::<String>(id).cloned();
    let words = |id: &str| {
        matches
            .get_many::<String>(id)
            .map(|words| words.cloned().collect::<Vec<_>>())
    };
    let (mut settings, sync_daily) = from;
    settings.url = text("url").unwrap_or(settings.url);
    settings.team_suffix = text("team-suffix").unwrap_or(settings.team_suffix);
    settings.cup_words = words("cup-word").unwrap_or(settings.cup_words);
    settings.practice_words = words("practice-word").unwrap_or(settings.practice_words);
    SourceInput {
        name,
        sync_daily: text("sync-daily").map_or(sync_daily, |daily| daily == "true"),
        source: Source::Svenskalag(settings),
    }
}

fn not_saved(error: SaveError) -> String {
    match error {
        SaveError::NameEmpty => "the name is empty",
        SaveError::NameTaken => "another source has that name",
        SaveError::Invalid(Invalid::UrlNotHttps) => {
            "the calendar address has to start with https:// or webcal://"
        }
        SaveError::SourceUnknown => "no source has that name",
        SaveError::Database => "could not write the source",
        SaveError::NotAudited => "the source was saved, but the audit log could not be written",
    }
    .to_string()
}

const EXTRA: &str = "this takes one source and its options; see --help";

async fn add(ctx: &Ctx, matches: &ArgMatches) -> CommandResult {
    if matches.contains_id("extra") {
        return Err(EXTRA.to_string());
    }
    let name = matches
        .get_one::<String>("name")
        .cloned()
        .ok_or("the source is missing")?;
    let unset = Svenskalag {
        url: String::new(),
        team_suffix: String::new(),
        cup_words: Vec::new(),
        practice_words: default_practice_words(),
    };
    let source = api::create_source(ctx, input(matches, name, (unset, true)))
        .await
        .map_err(not_saved)?;
    printed(source, matches.get_flag("json"))
}

async fn edit(ctx: &Ctx, matches: &ArgMatches) -> CommandResult {
    if matches.contains_id("extra") {
        return Err(EXTRA.to_string());
    }
    let old = named(ctx, matches).await?;
    let name = matches
        .get_one::<String>("new-name")
        .cloned()
        .unwrap_or(old.name);
    let Source::Svenskalag(settings) = old.source;
    let changed = input(matches, name, (settings, old.sync_daily));
    let source = api::update_source(ctx, old.id, changed)
        .await
        .map_err(not_saved)?;
    printed(source, matches.get_flag("json"))
}

/// Deletes a source when `--yes` is given; refuses and says what would go
/// when it is not.
async fn remove(ctx: &Ctx, matches: &ArgMatches) -> CommandResult {
    let source = named(ctx, matches).await?;
    if !matches.get_flag("yes") {
        return Err(format!(
            "{}: nothing is deleted. Removing it deletes the source with its run log and its \
             stored events ({}), for good. Run it again with --yes if that is right.",
            source.name, source.events
        ));
    }
    let removed = api::remove_source(ctx, source.id)
        .await
        .map_err(|error| match error {
            RemoveError::SourceUnknown => "no source has that name".to_string(),
            RemoveError::SyncRunning => format!(
                "{}: a sync of the source is running, so nothing is deleted. Try again in \
                 a minute.",
                source.name
            ),
            RemoveError::Database => "could not delete the source".to_string(),
            RemoveError::NotAudited => {
                "the source is deleted, but the audit log could not be written".to_string()
            }
        })?;
    if matches.get_flag("json") {
        return printed(removed, true);
    }
    Ok(format!(
        "{}: removed, with its stored events ({}).",
        removed.name, removed.events
    ))
}

/// The options that say what an event is.
fn event_options(command: Command) -> Command {
    let option = |name: &'static str| Arg::new(name).long(name).allow_hyphen_values(true);
    command
        .arg(
            option("kind")
                .value_parser(["match", "cup", "practice", "event"])
                .help("What it is (default: event)"),
        )
        .arg(
            option("title").help(
                "What it is called; a match or a cup with --home and --away can do without one",
            ),
        )
        .arg(option("start").help("When it starts, as \"2027-08-16 18:00\" in the club's time"))
        .arg(option("end").help("When it ends, written as the start"))
        .arg(option("team").help("Whose it is; empty for a club event"))
        .arg(option("venue").help("Where it is"))
        .arg(option("description").help("What else there is to know"))
        .arg(option("home").help("Of a match or a cup: who plays at home"))
        .arg(option("away").help("Of a match or a cup: who plays away"))
        .arg(option("series").help("Of a match or a cup: its series"))
        .arg(option("gathering").help("Of a match or a cup: when to gather, written as the start"))
}

/// `skali calendar event add|edit|delete`.
pub fn event_command() -> Command {
    let id = || {
        Arg::new("id")
            .required(true)
            .value_parser(value_parser!(i64))
            .help("The event's id")
    };
    let mut add = event_options(Command::new("add").about("Add an event"));
    for required in ["start", "end"] {
        add = add.mut_arg(required, |arg| arg.required(true));
    }
    let edit = event_options(
        Command::new("edit")
            .about("Change what is given of an event added in skali")
            .arg(id()),
    );
    let delete = Command::new("delete")
        .about("Delete an event added in skali")
        .arg(id());
    Command::new("event")
        .about("The events added in skali")
        .arg(flag("json", "Print JSON").global(true))
        .subcommand_required(true)
        .arg_required_else_help(true)
        .subcommand(add)
        .subcommand(edit)
        .subcommand(delete)
}

pub async fn event(ctx: Ctx, matches: ArgMatches) -> CommandResult {
    match matches.subcommand() {
        Some(("add", matches)) => {
            let unset = manual::Input {
                kind: Kind::Event,
                title: String::new(),
                starts_at: String::new(),
                ends_at: String::new(),
                team: String::new(),
                venue: String::new(),
                description: String::new(),
                home: None,
                away: None,
                series: None,
                gathers_at: None,
            };
            let added = manual::add_event(&ctx, event_input(matches, unset))
                .await
                .map_err(not_written)?;
            printed_event("added", added, matches.get_flag("json"))
        }
        Some(("edit", matches)) => {
            let id = event_id(matches)?;
            let old = manual::get_event(&ctx, id).await.map_err(not_written)?;
            let edited = manual::edit_event(&ctx, id, event_input(matches, old.into()))
                .await
                .map_err(not_written)?;
            printed_event("changed", edited, matches.get_flag("json"))
        }
        Some(("delete", matches)) => {
            let id = event_id(matches)?;
            manual::delete_event(&ctx, id).await.map_err(not_written)?;
            if matches.get_flag("json") {
                return Ok(json!({ "id": id }).to_string());
            }
            Ok(format!("Event {id} is deleted."))
        }
        _ => Err("event takes add, edit or delete".to_string()),
    }
}

fn event_id(matches: &ArgMatches) -> Result<i64, String> {
    matches
        .get_one::<i64>("id")
        .copied()
        .ok_or_else(|| "the event's id is missing".to_string())
}

/// The event the options make of `from`: what is not given stays.
fn event_input(matches: &ArgMatches, from: manual::Input) -> manual::Input {
    let text = |id: &str, old: String| matches.get_one::<String>(id).cloned().unwrap_or(old);
    let kept = |id: &str, old: Option<String>| matches.get_one::<String>(id).cloned().or(old);
    manual::Input {
        kind: match matches.get_one::<String>("kind").map(String::as_str) {
            Some("match") => Kind::Match,
            Some("cup") => Kind::Cup,
            Some("practice") => Kind::Practice,
            Some(_) => Kind::Event,
            None => from.kind,
        },
        title: text("title", from.title),
        starts_at: text("start", from.starts_at),
        ends_at: text("end", from.ends_at),
        team: text("team", from.team),
        venue: text("venue", from.venue),
        description: text("description", from.description),
        home: kept("home", from.home),
        away: kept("away", from.away),
        series: kept("series", from.series),
        gathers_at: kept("gathering", from.gathers_at),
    }
}

/// As the route answers it, or a line with the id to change it by.
fn printed_event(done: &str, written: manual::Written, as_json: bool) -> CommandResult {
    if as_json {
        return serde_json::to_string(&written).map_err(|error| error.to_string());
    }
    Ok(format!(
        "Event {} is {done}: {}",
        written.event.id, written.event.title
    ))
}

fn not_written(error: manual::Error) -> String {
    match error {
        manual::Error::TitleEmpty => {
            "the event needs a title; only a match or a cup with both --home and --away \
             can do without one"
        }
        manual::Error::EndBeforeStart => "the end is before the start",
        manual::Error::TimeInvalid => "write a time as \"2027-08-16 18:00\"",
        manual::Error::EventUnknown => "no event has that id",
        manual::Error::Imported => {
            "that event is imported: change it where it comes from, and sync"
        }
        manual::Error::Database => "could not write the event",
        manual::Error::NotAudited => {
            "the event was written, but the audit log could not be written"
        }
    }
    .to_string()
}
