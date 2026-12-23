//! The commands of the `games` module: `skali games ...`. They call the same
//! functions as the routes.

use chrono::NaiveDate;
use skali_module_api::clap::{value_parser, Arg, ArgAction, ArgMatches, Command};
use skali_module_api::serde_json::{self, json};
use skali_module_api::{CommandResult, Ctx};

use crate::api::{self, CreateError, DatesError, NewSeason, SourceError};
use crate::season::{Half, Season, SyncDate};
use crate::source::{default_timezone, Invalid, Source, Svenskalag};

/// `skali games seasons list|add|set-source|set-dates`.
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
    let set_dates = Command::new("set-dates")
        .about("Set the dates a season is planned to sync on; done ones stay")
        .arg(Arg::new("season").required(true).help("The season's name"))
        .arg(
            Arg::new("date")
                .num_args(0..)
                .help("Like 2027-07-01; with none, every planned date is removed"),
        );
    Command::new("seasons")
        .about("The seasons of the games")
        .arg(as_json)
        .subcommand_required(true)
        .arg_required_else_help(true)
        .subcommand(Command::new("list").about("Print every season, the latest first"))
        .subcommand(add)
        .subcommand(set_source)
        .subcommand(set_dates)
}

pub async fn seasons(ctx: Ctx, matches: ArgMatches) -> CommandResult {
    match matches.subcommand() {
        Some(("list", matches)) => list(&ctx, matches.get_flag("json")).await,
        Some(("add", matches)) => add(&ctx, matches).await,
        Some(("set-source", matches)) => set_source(&ctx, matches).await,
        Some(("set-dates", matches)) => set_dates(&ctx, matches).await,
        _ => Err("seasons takes list, add, set-source or set-dates".to_string()),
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

async fn id_of(ctx: &Ctx, name: &str) -> Result<i64, String> {
    read(ctx)
        .await?
        .iter()
        .find(|season| season.name == name.trim())
        .map(|season| season.id)
        .ok_or_else(|| "no season has that name".to_string())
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
    let id = id_of(ctx, name).await?;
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
    let id = id_of(ctx, &name).await?;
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
