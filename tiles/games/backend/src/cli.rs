//! The commands of the `games` module: `skali games ...`. They call the same
//! functions as the routes.

use std::fmt::Write;

use chrono::{DateTime, NaiveDate};
use chrono_tz::Tz;
use skali_module_api::clap::{value_parser, Arg, ArgAction, ArgMatches, Command};
use skali_module_api::serde::Serialize;
use skali_module_api::serde_json::{self, json};
use skali_module_api::{CommandResult, Ctx};

use crate::api::{
    self, CreateError, DatesError, NewSeason, RemoveError, SourceError, SyncSeasonError,
};
use crate::games::{Filter, Stored};
use crate::season::{Half, Season, SyncDate};
use crate::source::{default_timezone, Game, Invalid, Kind, Reason, Source, Status, Svenskalag};
use crate::sync::{Outcome, Preview, Run, SyncError, Trigger};

/// `skali games sync`.
pub fn sync_command() -> Command {
    Command::new("sync")
        .about("Bring a season's stored games up to date with its source")
        .arg(Arg::new("season").required(true).help("The season's name"))
        .arg(
            Arg::new("file")
                .long("file")
                .value_parser(value_parser!(std::path::PathBuf))
                .allow_hyphen_values(true)
                .help("A saved calendar file to read instead of fetching the calendar"),
        )
        .arg(
            Arg::new("dry-run")
                .long("dry-run")
                .action(ArgAction::SetTrue)
                .help("Write nothing"),
        )
        .arg(
            Arg::new("confirm")
                .long("confirm")
                .action(ArgAction::SetTrue)
                .help("Delete games also when it is more than half of those on these days"),
        )
        .arg(
            Arg::new("json")
                .long("json")
                .action(ArgAction::SetTrue)
                .help("Print JSON"),
        )
        // What was typed is repeated in no message: see `set-source`
        .arg(
            Arg::new("extra")
                .hide(true)
                .num_args(1..)
                .allow_hyphen_values(true),
        )
}

/// Syncs a season from a saved feed; with `--dry-run` it only prints what
/// that would change.
pub async fn sync(ctx: Ctx, matches: ArgMatches) -> CommandResult {
    if matches.contains_id("extra") {
        return Err("sync takes one season and its options; see --help".to_string());
    }
    let name = matches
        .get_one::<String>("season")
        .ok_or("the season is missing")?;
    let file = matches.get_one::<std::path::PathBuf>("file");
    let season = named(&ctx, name).await?;
    let fetched = api::fetched(&season);
    // Read or fetched only once the sync asks for it. The path is not
    // repeated: it may be the feed's address
    let feed = async {
        match file {
            Some(file) => std::fs::read(file)
                .map_err(|error| format!("could not read the file: {}", error.kind())),
            None => fetched.await,
        }
    };
    let confirmed = matches.get_flag("confirm");
    let as_json = matches.get_flag("json");
    if !matches.get_flag("dry-run") {
        let run = api::sync_season(&ctx, &season, Trigger::Cli, feed, confirmed)
            .await
            .map_err(|error| match error {
                SyncSeasonError::Sync(error) => sync_refused(error),
                SyncSeasonError::NotAudited => {
                    "the sync is logged, but the audit log could not be written".to_string()
                }
            })?;
        return synced(&season.name, &run, as_json);
    }
    let preview = api::preview_sync(&ctx, &season, feed, confirmed)
        .await
        .map_err(sync_refused)?;
    if as_json {
        let printed = NamedPreview {
            season: &season.name,
            preview: &preview,
        };
        return serde_json::to_string(&printed).map_err(|error| error.to_string());
    }
    Ok(preview_text(&season.name, &preview))
}

fn sync_refused(error: SyncError) -> String {
    match error {
        SyncError::NoSource => {
            "that season has no source: set it with `games seasons set-source`".to_string()
        }
        SyncError::SeasonUnknown => "no season has that name".to_string(),
        SyncError::AlreadyRunning => "a sync is already running".to_string(),
        SyncError::Feed(error) => error,
        SyncError::Database => "could not sync the season".to_string(),
    }
}

/// What a sync that ran says: an error when it changed nothing.
fn synced(season: &str, run: &Run, as_json: bool) -> CommandResult {
    let counts = run.counts;
    let why = run.error.as_deref().unwrap_or_default();
    match run.result {
        Outcome::Stopped => Err(format!(
            "{season}: stopped, nothing is changed: {why}. It would add {}, update {}, \
             cancel {} and delete {}. Run it with --confirm if that is right.",
            counts.added, counts.updated, counts.cancelled, counts.deleted
        )),
        Outcome::Failed => Err(format!("{season}: failed, nothing is changed: {why}")),
        Outcome::Ok if as_json => serde_json::to_string(run).map_err(|error| error.to_string()),
        Outcome::Ok => Ok(format!(
            "{season}: synced: {} added, {} updated, {} cancelled, {} deleted.",
            counts.added, counts.updated, counts.cancelled, counts.deleted
        )),
    }
}

#[derive(Serialize)]
#[serde(crate = "skali_module_api::serde")]
struct NamedPreview<'a> {
    season: &'a str,
    #[serde(flatten)]
    preview: &'a Preview,
}

fn of(stored: &[Stored]) -> Vec<&Game> {
    stored.iter().map(|stored| &stored.game).collect()
}

fn preview_text(season: &str, preview: &Preview) -> String {
    let Preview {
        feed,
        changes,
        would_stop,
    } = preview;
    let counts = changes.counts();
    let mut text = format!(
        "{season}: a sync would add {}, update {}, cancel {} and delete {}, on the days \
         {} to {}. A dry run: nothing is written.",
        counts.added, counts.updated, counts.cancelled, counts.deleted, feed.from, feed.to,
    );
    let added = changes.added.iter().collect::<Vec<_>>();
    for (heading, games) in [
        ("To add:", added),
        ("To update:", of(&changes.updated)),
        ("To cancel:", of(&changes.cancelled)),
        ("To delete:", of(&changes.deleted)),
    ] {
        if !games.is_empty() {
            let _ = write!(text, "\n{heading}");
        }
        for game in games {
            let _ = write!(text, "\n{}", game_line(game));
        }
    }
    if let Some(why) = would_stop {
        let _ = write!(
            text,
            "\nA sync would stop and change nothing: {why}. Run it with --confirm if that \
             is right."
        );
    }
    if !feed.skipped.is_empty() {
        text.push_str("\nSkipped, though the title says a game:");
    }
    for skipped in &feed.skipped {
        let date = skipped.date.map(|date| date.to_string());
        let reason = match skipped.reason {
            Reason::NoStart => "no readable start",
            Reason::NoUid => "no uid",
            Reason::NoTeam => "no team after //",
            Reason::SameUid => "the uid of an earlier game",
        };
        let date = date.as_deref().unwrap_or("no date");
        let _ = write!(text, "\n  {date}  {}: {reason}", skipped.title);
    }
    if !feed.unrecognised.is_empty() {
        text.push_str("\nNot taken as games, by title:");
    }
    for other in &feed.unrecognised {
        let title = match other.title.as_str() {
            "" => "(no title)",
            title => title,
        };
        let _ = write!(text, "\n  {} x {title}", other.count);
    }
    let other = counted(
        feed.other_events,
        "event that is not a game",
        "events that are not games",
    );
    let outside = counted(
        feed.outside_window,
        "game on other days",
        "games on other days",
    );
    let _ = write!(text, "\nLeft out: {other}, {outside}.");
    text
}

fn counted(count: usize, one: &str, many: &str) -> String {
    format!("{count} {}", if count == 1 { one } else { many })
}

/// Date, time, kind, team and who plays, then what else there is to say.
fn game_line(game: &Game) -> String {
    let clock = |time: DateTime<Tz>| time.format("%H:%M");
    let start = game.starts_at.date_naive();
    let when = if game.all_day {
        // The end is the midnight after the last day
        match game.ends_at.date_naive().pred_opt() {
            Some(last) if last > start => format!("{start} to {last}, all day"),
            _ => format!("{start}, all day"),
        }
    } else {
        let (from, to) = (clock(game.starts_at), clock(game.ends_at));
        format!("{start} {from}-{to}")
    };
    let kind = match game.kind {
        Kind::Match => "match",
        Kind::Cup => "cup",
    };
    let who = match (&game.home, &game.away) {
        (Some(home), Some(away)) => match &game.series {
            Some(series) => format!("{home} - {away} ({series})"),
            None => format!("{home} - {away}"),
        },
        _ => game.title.clone(),
    };
    let mut line = format!("{when}  {kind}  {}  {who}", game.team);
    if game.status == Status::Cancelled {
        line.push_str("  CANCELLED");
    }
    if game.gathers_at != game.starts_at {
        let _ = write!(line, ", gathers {}", clock(game.gathers_at));
    }
    if !game.venue.is_empty() {
        let _ = write!(line, ", at {}", game.venue);
    }
    line
}

/// `skali games games <season>`.
pub fn games_command() -> Command {
    listing("games", "Print the stored games of a season").arg(
        Arg::new("team")
            .long("team")
            .allow_hyphen_values(true)
            .help("Only the games of this team"),
    )
}

/// `skali games runs <season>`.
pub fn runs_command() -> Command {
    listing("runs", "Print the syncs of a season, the latest first")
}

/// A command that prints something of one season.
fn listing(name: &'static str, about: &'static str) -> Command {
    Command::new(name)
        .about(about)
        .arg(Arg::new("season").required(true).help("The season's name"))
        .arg(
            Arg::new("json")
                .long("json")
                .action(ArgAction::SetTrue)
                .help("Print JSON"),
        )
        // What was typed is repeated in no message: see `set-source`
        .arg(
            Arg::new("extra")
                .hide(true)
                .num_args(1..)
                .allow_hyphen_values(true),
        )
}

/// The season a listing command names.
async fn listed(ctx: &Ctx, matches: &ArgMatches) -> Result<Season, String> {
    if matches.contains_id("extra") {
        return Err("this takes one season and its options; see --help".to_string());
    }
    let name = matches
        .get_one::<String>("season")
        .ok_or("the season is missing")?;
    named(ctx, name).await
}

pub async fn games(ctx: Ctx, matches: ArgMatches) -> CommandResult {
    let filter = Filter {
        season: Some(listed(&ctx, &matches).await?.id),
        team: matches.get_one::<String>("team").cloned(),
        ..Filter::default()
    };
    let games = api::games(&ctx, &filter)
        .await
        .map_err(|_| "could not read the games")?;
    if matches.get_flag("json") {
        return Ok(json!({ "games": games }).to_string());
    }
    let lines: Vec<String> = of(&games).into_iter().map(game_line).collect();
    Ok(lines.join("\n"))
}

pub async fn runs(ctx: Ctx, matches: ArgMatches) -> CommandResult {
    let season = listed(&ctx, &matches).await?;
    let runs = api::runs(&ctx, season.id, None)
        .await
        .map_err(|_| "could not read the runs")?;
    if matches.get_flag("json") {
        return Ok(json!({ "runs": runs }).to_string());
    }
    let timezone = api::timezone_of(&season);
    let ids: Vec<i64> = runs.iter().filter_map(|run| run.actor_user_id).collect();
    let names = ctx
        .display_names(&ids)
        .await
        .map_err(|_| "could not read who started the syncs")?;
    let lines: Vec<String> = runs
        .iter()
        .map(|run| {
            let by = run.actor_user_id.and_then(|id| names.get(&id));
            run_line(run, by.map(String::as_str), timezone)
        })
        .collect();
    Ok(lines.join("\n"))
}

/// When a sync ran, who started it and how it ended.
fn run_line(run: &Run, by: Option<&str>, timezone: Tz) -> String {
    let started = run.started_at.with_timezone(&timezone);
    let mut line = format!("{}  {}", started.format("%Y-%m-%d %H:%M"), run.trigger);
    if let Some(name) = by {
        let _ = write!(line, " by {name}");
    }
    let counts = run.counts;
    let why = run.error.as_deref().unwrap_or_default();
    let _ = match run.result {
        Outcome::Ok => write!(
            line,
            "  ok: {} added, {} updated, {} cancelled, {} deleted",
            counts.added, counts.updated, counts.cancelled, counts.deleted
        ),
        // Its counts are of what it did not do
        Outcome::Stopped => write!(
            line,
            "  stopped: {why}; would have added {}, updated {}, cancelled {}, deleted {}",
            counts.added, counts.updated, counts.cancelled, counts.deleted
        ),
        Outcome::Failed => write!(line, "  failed: {why}"),
    };
    line
}

/// `skali games seasons list|add|remove|set-source|set-dates`.
pub fn seasons_command() -> Command {
    let as_json = Arg::new("json")
        .long("json")
        .action(ArgAction::SetTrue)
        .global(true)
        .help("Print JSON");
    let add = Command::new("add")
        .about("Create a season with the dates of its half year")
        .arg(
            Arg::new("half")
                .long("half")
                .required(true)
                .value_parser(["spring", "autumn"]),
        )
        .arg(
            Arg::new("year")
                .long("year")
                .required(true)
                .value_parser(value_parser!(i32)),
        )
        .arg(
            Arg::new("name")
                .long("name")
                .help("Default: VT-<yy> or HT-<yy>"),
        );
    // Every option takes what follows it, whatever it starts with, so that
    // clap has no reason to repeat a value: an address can carry a key
    let option = |name: &'static str| Arg::new(name).long(name).allow_hyphen_values(true);
    let set_source = Command::new("set-source")
        .about("Set the Svenskalag settings of a season, replacing those it had")
        .arg(Arg::new("season").required(true).help("The season's name"))
        .arg(
            option("url")
                .required(true)
                .help("The calendar address: https:// or webcal://"),
        )
        .arg(option("team-suffix").help("What the source adds to a team's name"))
        .arg(
            option("cup-word")
                .action(ArgAction::Append)
                .help("A word that marks a cup game; repeat it for more"),
        )
        .arg(option("timezone").help("Default: Europe/Stockholm"))
        // Takes what fits nowhere else, which clap would otherwise print
        .arg(
            Arg::new("extra")
                .hide(true)
                .num_args(1..)
                .allow_hyphen_values(true),
        );
    let remove = Command::new("remove")
        .about("Delete a season with its games, sync dates and run log, for good")
        .arg(Arg::new("season").required(true).help("The season's name"))
        .arg(
            Arg::new("yes")
                .long("yes")
                .action(ArgAction::SetTrue)
                .help("Delete; without it, only say what would be deleted"),
        );
    let set_dates = Command::new("set-dates")
        .about("Set the dates a season is planned to sync on; done ones stay")
        .arg(Arg::new("season").required(true).help("The season's name"))
        .arg(Arg::new("date").num_args(0..).help("Like 2027-07-01"))
        .arg(
            Arg::new("none")
                .long("none")
                .action(ArgAction::SetTrue)
                .help("Remove every planned date; takes no dates"),
        );
    Command::new("seasons")
        .about("The seasons of the games")
        .arg(as_json)
        .subcommand_required(true)
        .arg_required_else_help(true)
        .subcommand(Command::new("list").about("Print every season, the latest first"))
        .subcommand(add)
        .subcommand(remove)
        .subcommand(set_source)
        .subcommand(set_dates)
}

pub async fn seasons(ctx: Ctx, matches: ArgMatches) -> CommandResult {
    match matches.subcommand() {
        Some(("list", matches)) => list(&ctx, matches.get_flag("json")).await,
        Some(("add", matches)) => add(&ctx, matches).await,
        Some(("remove", matches)) => remove(&ctx, matches).await,
        Some(("set-source", matches)) => set_source(&ctx, matches).await,
        Some(("set-dates", matches)) => set_dates(&ctx, matches).await,
        _ => Err("seasons takes list, add, remove, set-source or set-dates".to_string()),
    }
}

async fn list(ctx: &Ctx, as_json: bool) -> CommandResult {
    let mut seasons = read(ctx).await?;
    seasons.iter_mut().for_each(Season::hide_address);
    if as_json {
        return Ok(json!({ "seasons": seasons }).to_string());
    }
    Ok(seasons.iter().map(line).collect::<Vec<_>>().join("\n"))
}

async fn read(ctx: &Ctx) -> Result<Vec<Season>, String> {
    api::seasons(ctx)
        .await
        .map_err(|error| format!("could not read the seasons: {error}"))
}

async fn named(ctx: &Ctx, name: &str) -> Result<Season, String> {
    read(ctx)
        .await?
        .into_iter()
        .find(|season| season.name == name.trim())
        .ok_or_else(|| "no season has that name".to_string())
}

/// Deletes a season when `--yes` is given; refuses and says what would go
/// when it is not.
async fn remove(ctx: &Ctx, matches: &ArgMatches) -> CommandResult {
    let name = matches
        .get_one::<String>("season")
        .ok_or("the season is missing")?;
    let season = named(ctx, name).await?;
    if !matches.get_flag("yes") {
        return Err(format!(
            "{}: nothing is deleted. Removing it deletes the season with its {}, its sync \
             dates and its run log, for good. Run it again with --yes if that is right.",
            season.name,
            stored_games(season.games)
        ));
    }
    let removed = api::remove_season(ctx, season.id)
        .await
        .map_err(|error| match error {
            RemoveError::SeasonUnknown => "no season has that name".to_string(),
            RemoveError::SyncRunning => format!(
                "{}: a sync of the season is running, so nothing is deleted. Try again in \
                 a minute.",
                season.name
            ),
            RemoveError::Database => "could not delete the season".to_string(),
            RemoveError::NotAudited => {
                "the season is deleted, but the audit log could not be written".to_string()
            }
        })?;
    if matches.get_flag("json") {
        return serde_json::to_string(&removed).map_err(|error| error.to_string());
    }
    Ok(format!(
        "{}: removed, with {}.",
        removed.name,
        stored_games(removed.games)
    ))
}

fn stored_games(count: i64) -> String {
    let count = usize::try_from(count).unwrap_or_default();
    counted(count, "stored game", "stored games")
}

async fn set_dates(ctx: &Ctx, matches: &ArgMatches) -> CommandResult {
    let name = matches
        .get_one::<String>("season")
        .ok_or("the season is missing")?;
    let dates = matches
        .get_many::<String>("date")
        .unwrap_or_default()
        .map(|date| date.parse::<NaiveDate>())
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| BAD_DATE)?;
    // Removing them all has to be asked for, not come from a forgotten date
    match (dates.is_empty(), matches.get_flag("none")) {
        (true, false) => {
            return Err("give the dates, or --none to remove every planned date".to_string())
        }
        (false, true) => return Err("--none cannot be combined with dates".to_string()),
        _ => {}
    }
    let id = named(ctx, name).await?.id;
    let mut season = api::set_sync_dates(ctx, id, dates)
        .await
        .map_err(|error| match error {
            DatesError::Invalid => BAD_DATE,
            DatesError::Twice => "the same date is given twice",
            DatesError::SeasonUnknown => "no season has that name",
            DatesError::Database => "could not write the dates",
            DatesError::NotAudited => {
                "the dates were saved, but the audit log could not be written"
            }
        })?;
    season.hide_address();
    if matches.get_flag("json") {
        return printed(&season, true);
    }
    let dates: Vec<String> = season.sync_dates.iter().map(SyncDate::to_string).collect();
    let dates = match dates.is_empty() {
        true => "none".to_string(),
        false => dates.join(", "),
    };
    Ok(format!("{}  sync dates: {dates}", line(&season)))
}

const BAD_DATE: &str = "write each date like 2027-07-01, in a year from 2000 to 2099";

async fn set_source(ctx: &Ctx, matches: &ArgMatches) -> CommandResult {
    // What was typed is repeated in no message: it can carry a private key
    if matches.contains_id("extra") {
        return Err("set-source takes one season and its options; see --help".to_string());
    }
    let text = |name: &str| matches.get_one::<String>(name).cloned();
    let name = text("season").ok_or("the season is missing")?;
    let id = named(ctx, &name).await?.id;
    let source = Source::Svenskalag(Svenskalag {
        url: text("url").ok_or("--url is missing")?,
        team_suffix: text("team-suffix").unwrap_or_default(),
        cup_words: matches
            .get_many::<String>("cup-word")
            .map(|words| words.cloned().collect())
            .unwrap_or_default(),
        timezone: text("timezone").unwrap_or_else(default_timezone),
    });
    let mut season = api::set_source(ctx, id, source)
        .await
        .map_err(|error| match error {
            SourceError::Invalid(Invalid::UrlNotHttps) => {
                "the calendar address has to start with https:// or webcal://"
            }
            SourceError::Invalid(Invalid::TimezoneUnknown) => {
                "that timezone is not known: write it like Europe/Stockholm"
            }
            SourceError::SeasonUnknown => "no season has that name",
            SourceError::Database => "could not write the source",
            SourceError::NotAudited => {
                "the source was saved, but the audit log could not be written"
            }
        })?;
    season.hide_address();
    printed(&season, matches.get_flag("json"))
}

fn printed(season: &Season, as_json: bool) -> CommandResult {
    if as_json {
        return serde_json::to_string(season).map_err(|error| error.to_string());
    }
    Ok(line(season))
}

async fn add(ctx: &Ctx, matches: &ArgMatches) -> CommandResult {
    let half = match matches.get_one::<String>("half").map(String::as_str) {
        Some("spring") => Half::Spring,
        _ => Half::Autumn,
    };
    let year = *matches.get_one::<i32>("year").ok_or("--year is missing")?;
    let name = matches
        .get_one::<String>("name")
        .cloned()
        .unwrap_or_else(|| half.default_name(year));
    let new = NewSeason { half, year, name };
    let season = api::create_season(ctx, new)
        .await
        .map_err(|error| match error {
            CreateError::NameEmpty => "the name is empty",
            CreateError::NameTaken => "another season has that name",
            CreateError::YearInvalid => "no season can be in that year: 2000 to 2099",
            CreateError::Database => "could not write the season",
            CreateError::NotAudited => {
                "the season was created, but the audit log could not be written"
            }
        })?;
    printed(&season, matches.get_flag("json"))
}

fn line(season: &Season) -> String {
    format!(
        "{}  {} to {}",
        season.name, season.starts_on, season.ends_on
    )
}
