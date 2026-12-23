//! The commands of the `games` module: `skali games ...`. They call the same
//! functions as the routes.

use skali_module_api::clap::{value_parser, Arg, ArgAction, ArgMatches, Command};
use skali_module_api::serde_json::{self, json};
use skali_module_api::{CommandResult, Ctx};

use crate::api::{self, CreateError, NewSeason};
use crate::season::{Half, Season};

/// `skali games seasons list|add`.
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
    Command::new("seasons")
        .about("The seasons of the games")
        .arg(as_json)
        .subcommand_required(true)
        .arg_required_else_help(true)
        .subcommand(Command::new("list").about("Print every season, the latest first"))
        .subcommand(add)
}

pub async fn seasons(ctx: Ctx, matches: ArgMatches) -> CommandResult {
    match matches.subcommand() {
        Some(("list", matches)) => list(&ctx, matches.get_flag("json")).await,
        Some(("add", matches)) => add(&ctx, matches).await,
        _ => Err("seasons takes list or add".to_string()),
    }
}

async fn list(ctx: &Ctx, as_json: bool) -> CommandResult {
    let seasons = api::seasons(ctx)
        .await
        .map_err(|error| format!("could not read the seasons: {error}"))?;
    if as_json {
        return Ok(json!({ "seasons": seasons }).to_string());
    }
    Ok(seasons.iter().map(line).collect::<Vec<_>>().join("\n"))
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
    if matches.get_flag("json") {
        return serde_json::to_string(&season).map_err(|error| error.to_string());
    }
    Ok(line(&season))
}

fn line(season: &Season) -> String {
    format!(
        "{}  {} to {}",
        season.name, season.starts_on, season.ends_on
    )
}
