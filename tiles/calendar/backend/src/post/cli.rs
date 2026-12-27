//! `skali calendar post render` and `send`.

use std::collections::HashMap;
use std::path::PathBuf;

use chrono::{NaiveDate, Utc};
use skali_module_api::clap::{value_parser, Arg, ArgAction, ArgMatches, Command};
use skali_module_api::serde::Deserialize;
use skali_module_api::{serde_json, CommandResult, Ctx};

use super::image::{self, Image};
use super::look::LookInput;
use super::mail;
use super::names::Language;
use super::render::{render_png, NotDrawn};
use super::rows::{rename, rows, Input, Misnamed, Names, NAME_MOST};
use super::template::Templates;
use super::{games, saved, settings, weekend_of};

/// `skali calendar post render` and `send`.
pub fn post_command() -> Command {
    let option = |name: &'static str| Arg::new(name).long(name).allow_hyphen_values(true);
    let path = |name| option(name).value_parser(value_parser!(PathBuf));
    let render = Command::new("render")
        .about("Draw the home games of a weekend on a background and print the post text")
        .after_help("What the look options leave out is as saved on the Post picture tab of the calendar settings.")
        .arg(
            path("background")
                .help("The picture to draw on: PNG, JPEG or WebP. Default: the stored background"),
        )
        .arg(path("out").required(true).help("Where to write the PNG"))
        .arg(path("games").help(
            "Draw the games of this JSON file, `{\"games\": [...]}` with the fields of the \
             calendar's events, instead of the stored ones",
        ))
        .arg(option("name").action(ArgAction::Append).help(
            "A shorter name in this post only: <row>:home=<name> for our team or \
             <row>:away=<name> for the opponent. May be given several times",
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
        .subcommand(
            Command::new("send")
                .about("Mail the coming weekend's post now, for debugging")
                .after_help("The weekly mail is still sent.")
                .arg(
                    Arg::new("to")
                        .long("to")
                        .help("Only this address. Default: the list of recipients"),
                ),
        )
}

pub async fn post(ctx: Ctx, matches: ArgMatches) -> CommandResult {
    match matches.subcommand() {
        Some(("render", matches)) => render(&ctx, matches).await,
        Some(("send", matches)) => send(&ctx, matches).await,
        _ => Err("post takes render or send".to_string()),
    }
}

/// Answers a line for each address, and fails when one got nothing.
async fn send(ctx: &Ctx, matches: &ArgMatches) -> CommandResult {
    let to = matches.get_one::<String>("to").cloned();
    let send = |mail| async { ctx.mail().send(mail).await };
    let sent = mail::send_now(ctx, Utc::now(), to, send).await?;
    let lines: Vec<String> = sent
        .addresses
        .iter()
        .map(|(address, why)| match why {
            None => format!("{address}: sent"),
            Some(why) => format!("{address}: not sent, {why}"),
        })
        .collect();
    match sent.outcome.result {
        "sent" => Ok(lines.join("\n")),
        "no_games" => Ok("no home games the coming weekend: nothing was sent".to_string()),
        "no_recipients" => Ok("no recipients: nothing was sent".to_string()),
        _ => Err(lines.join("\n")),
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
                "there is no stored background: upload one in the calendar settings or give \
                 --background",
            )?,
    };

    let date = matches.get_one::<NaiveDate>("weekend").copied();
    let (saturday, sunday) = weekend_of(ctx, date);
    let games = match matches.get_one::<PathBuf>("games") {
        Some(file) => filed(file, saturday, sunday)?,
        None => stored(ctx, saturday, sunday).await?,
    };
    let mut listed = rows(games, &venues);
    if listed.days.is_empty() {
        return Err("no home games at the venues this weekend".to_string());
    }
    let names = shorter(matches.get_many::<String>("name").unwrap_or_default())?;
    rename(&mut listed.days, &names).map_err(|misnamed| match misnamed {
        Misnamed::Name => format!("a name in --name is 1 to {NAME_MOST} characters"),
        Misnamed::Row(row) => format!("--name: there is no row {row} in the post"),
    })?;

    let picture = render_png(
        &listed.days,
        &look,
        &templates,
        &background.bytes,
        &background.content_type,
        language,
    )
    .map_err(NotDrawn::message)?;
    std::fs::write(path("out")?, picture)
        .map_err(|error| format!("could not write the picture: {}", error.kind()))?;
    Ok(templates.render(&listed.days, language))
}

/// The shorter names of `--name`, by row.
fn shorter<'a>(
    written: impl Iterator<Item = &'a String>,
) -> Result<HashMap<String, Names>, &'static str> {
    const WRITTEN: &str = "--name is written <row>:home=<name> or <row>:away=<name>";
    let mut names: HashMap<String, Names> = HashMap::new();
    for one in written {
        let (row, rest) = one.split_once(':').ok_or(WRITTEN)?;
        let (side, name) = rest.split_once('=').ok_or(WRITTEN)?;
        if row.is_empty() {
            return Err(WRITTEN);
        }
        let of_row = names.entry(row.to_string()).or_default();
        match side {
            "home" => of_row.home = Some(name.to_string()),
            "away" => of_row.away = Some(name.to_string()),
            _ => return Err(WRITTEN),
        }
    }
    Ok(names)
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
        .map_err(|error| format!("the games file cannot be read: {error}"))?;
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
    let games = games(ctx, from, to)
        .await
        .map_err(|_| "could not read the games")?;
    Ok(games.into_iter().map(Input::from).collect())
}
