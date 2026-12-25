//! `skali games post render`.

use std::path::PathBuf;

use chrono::{NaiveDate, NaiveTime, Utc};
use chrono_tz::Tz;
use skali_module_api::clap::{value_parser, Arg, ArgAction, ArgMatches, Command};
use skali_module_api::serde::Deserialize;
use skali_module_api::{serde_json, CommandResult, Ctx};

use super::image::{self, Image};
use super::look::LookInput;
use super::names::Language;
use super::render::render_png;
use super::rows::{rows, Input};
use super::template::Templates;
use super::weekend;
use super::{saved, settings};
use crate::api;
use crate::games::{Filter, Listed};

/// `skali games post render`.
pub fn post_command() -> Command {
    let option = |name: &'static str| Arg::new(name).long(name).allow_hyphen_values(true);
    let path = |name| option(name).value_parser(value_parser!(PathBuf));
    let render = Command::new("render")
        .about("Draw the home games of a weekend on a background and print the post text")
        .after_help("What the look options leave out is as saved on the Weekend post tab.")
        .arg(
            path("background")
                .help("The picture to draw on: PNG, JPEG or WebP. Default: the stored background"),
        )
        .arg(path("out").required(true).help("Where to write the PNG"))
        .arg(path("games").help(
            "Draw the games of this file, as `games games <season> --json` prints them, \
             instead of the stored ones",
        ))
        .arg(option("venues").help("The home venues, comma-separated. Default: the saved ones"))
        .arg(
            option("weekend")
                .value_parser(value_parser!(NaiveDate))
                .help(
                    "Any date in the weekend, like 2027-02-06; a weekday gives the coming \
                     one. Default: the next weekend",
                ),
        )
        .arg(
            option("font")
                .help("Inter, Montserrat, Oswald, Roboto Condensed, Bebas Neue or Titillium Web"),
        )
        .arg(option("colour1").help("The chips of the teams with a prefix, like #f4a582"))
        .arg(option("colour2").help("The chips of the other teams"))
        .arg(option("text-colour").help("The headings, times and opponents, like #ffffff"))
        .arg(option("area").help("left,top,width,height in percent; like 50,0,50,100"))
        .arg(option("area-many").help("As --area, for 5 rows and more with --auto-adjust"))
        .arg(
            Arg::new("auto-adjust")
                .long("auto-adjust")
                .action(ArgAction::SetTrue)
                .help(
                    "Pick row spacing, heading size and area by the number of rows, and centre \
                     the list; without --area and --area-many in the standard areas",
                ),
        )
        .arg(option("panel-colour").help("The panel behind the list, like #000000"))
        .arg(option("panel-opacity").help("0 to 100; 0 is no panel"))
        .arg(option("opponent-weight").help("regular, semibold or bold"))
        .arg(option("row-spacing").help("90 to 300 percent of the usual row height"))
        .arg(option("heading-size").help("80 to 200 percent of the usual heading"))
        .arg(option("date-weight").help("regular, semibold or bold"))
        .arg(option("prefixes").help("Teams that start with one get colour 1, like F,D"))
        .arg(option("post-template").help("With {days}"))
        .arg(
            option("line-template")
                .help("With {time}, {home}, {away}, {team}, {opponent}, {venue} and {series}"),
        )
        .arg(
            option("day-template").help("With {weekday}, {Weekday}, {day}, {month} and {monthnum}"),
        )
        .arg(
            option("language")
                .value_parser(["sv", "en"])
                .default_value("sv")
                .help("Of the weekday and month names"),
        );
    Command::new("post")
        .about("The weekend post")
        .subcommand_required(true)
        .arg_required_else_help(true)
        .subcommand(render)
}

pub async fn post(ctx: Ctx, matches: ArgMatches) -> CommandResult {
    match matches.subcommand() {
        Some(("render", matches)) => render(&ctx, matches).await,
        _ => Err("post takes render".to_string()),
    }
}

/// Writes the picture to `--out` and answers the post text.
async fn render(ctx: &Ctx, matches: &ArgMatches) -> CommandResult {
    let text = |name: &str| matches.get_one::<String>(name).map(String::as_str);
    // What the flags leave out is as the saved look has it
    let look = saved::load(ctx.db())
        .await
        .map_err(|_| "could not read the saved look")?
        .look(LookInput {
            area: text("area"),
            font: text("font"),
            colour1: text("colour1"),
            colour2: text("colour2"),
            text_colour: text("text-colour"),
            team_prefixes: text("prefixes"),
            panel_colour: text("panel-colour"),
            panel_opacity: text("panel-opacity"),
            opponent_weight: text("opponent-weight"),
            row_spacing: text("row-spacing"),
            heading_size: text("heading-size"),
            date_weight: text("date-weight"),
            auto_adjust: matches.get_flag("auto-adjust"),
            area_many: text("area-many"),
        })?;
    let saved = settings::load(ctx.db())
        .await
        .map_err(|_| "could not read the settings")?;
    let templates = Templates::new(
        text("post-template").or(Some(&saved.post_template)),
        text("line-template").or(Some(&saved.line_template)),
        text("day-template").or(Some(&saved.day_template)),
    )?;
    let language = match text("language") {
        Some("en") => Language::English,
        _ => Language::Swedish,
    };
    let venues: Vec<String> = match text("venues") {
        Some(written) => written.split(',').map(str::to_string).collect(),
        None => saved.home_venues,
    };

    let path = |name: &str| matches.get_one::<PathBuf>(name).ok_or("a path is missing");
    let background = match matches.get_one::<PathBuf>("background") {
        Some(file) => given(file)?,
        None => image::background(ctx.db())
            .await
            .map_err(|_| "could not read the stored background")?
            .ok_or(
                "there is no stored background: upload one in the games settings or give \
                 --background",
            )?,
    };

    let (saturday, sunday) = match matches.get_one::<NaiveDate>("weekend") {
        // The weekend of the week of that date, whatever the timezone
        Some(date) => weekend::next(date.and_time(NaiveTime::MIN).and_utc(), Tz::UTC),
        None => {
            let zone = super::zone(ctx)
                .await
                .map_err(|_| "could not read the seasons")?;
            weekend::next(Utc::now(), zone)
        }
    };
    let games = match matches.get_one::<PathBuf>("games") {
        Some(file) => filed(file, saturday, sunday)?,
        None => stored(ctx, saturday, sunday).await?,
    };
    let listed = rows(games, &venues);
    if listed.days.is_empty() {
        return Err("no home games at the venues this weekend".to_string());
    }

    let picture = render_png(
        &listed.days,
        &look,
        &templates,
        &background.bytes,
        &background.content_type,
        language,
    )?;
    std::fs::write(path("out")?, picture)
        .map_err(|error| format!("could not write the picture: {}", error.kind()))?;
    Ok(templates.render(&listed.days, language))
}

/// The background of the file of `--background`.
fn given(file: &PathBuf) -> Result<Image, String> {
    let bytes = read(file, "the background")?;
    let content_type = image::content_type(&bytes)
        .ok_or("the background has to be a PNG, JPEG or WebP picture")?;
    Ok(Image {
        content_type: content_type.to_string(),
        bytes,
    })
}

fn read(path: &PathBuf, what: &str) -> Result<Vec<u8>, String> {
    std::fs::read(path).map_err(|error| format!("could not read {what}: {}", error.kind()))
}

/// The games of the weekend among those of the file.
fn filed(file: &PathBuf, from: NaiveDate, to: NaiveDate) -> Result<Vec<Input>, String> {
    let mut printed: Printed = serde_json::from_slice(&read(file, "the games file")?)
        .map_err(|error| format!("the games file is not like `games --json` prints: {error}"))?;
    printed
        .games
        .retain(|game| (from..=to).contains(&game.starts_at.date_naive()));
    Ok(printed.games)
}

#[derive(Deserialize)]
#[serde(crate = "skali_module_api::serde")]
struct Printed {
    games: Vec<Input>,
}

/// The stored games of the weekend, of every status.
async fn stored(ctx: &Ctx, from: NaiveDate, to: NaiveDate) -> Result<Vec<Input>, String> {
    let filter = Filter {
        from: Some(from),
        to: Some(to),
        ..Filter::default()
    };
    let games = api::games(ctx, &filter)
        .await
        .map_err(|_| "could not read the games")?;
    Ok(games
        .into_iter()
        .map(Listed::from)
        .map(Input::from)
        .collect())
}
