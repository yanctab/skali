//! The module's MCP tools: how an LLM reads the calendar (ADR 0020).

use std::collections::HashMap;

use chrono::{DateTime, Datelike, FixedOffset, NaiveDate};
use skali_module_api::serde::{de::DeserializeOwned, Deserialize, Serialize};
use skali_module_api::serde_json::{self, json, Value};
use skali_module_api::{Ctx, Tool, ToolResult};

use crate::api::{self, Asked, Found, ReadError, MOST};
use crate::clashes::Mark;
use crate::events::Listed;
use crate::post::rows::{self, by_day, is_home, Input};
use crate::post::{self, settings};
use crate::source::Status;
use crate::{events, group, season, zone};

/// The permission of the tools of the club calendar.
const PERMISSION: &str = "read";

/// The permission of the tools of the game schedule.
const GAMES_PERMISSION: &str = "games.read";

/// How many events `list_events` and `list_games` give without a `limit`.
const DEFAULT_EVENTS: i64 = 50;

pub fn list_events() -> Tool {
    Tool::new(
        "list_events",
        "List the events of the organization's calendar, the earliest first: matches, cups, \
         practices and other events, each with its id and its origin (svenskalag when imported, \
         manual when added by hand). Without season and from, the list starts today; with season \
         and no from, at the season's first day. An event without a team is a club event, listed \
         along with the asked teams unless club is false. Cancelled events are included, with \
         status cancelled. The team names are those list_calendar_teams gives.",
        json!({
            "type": "object",
            "properties": {
                "team": {
                    "type": "array",
                    "items": { "type": "string" },
                    "description": "Teams, named as list_calendar_teams gives them; case is \
                                    ignored"
                },
                "from": { "type": "string", "description": "The first day, as 2027-08-31" },
                "to": { "type": "string", "description": "The last day, as 2027-08-31" },
                "season": {
                    "type": "string",
                    "description": "A half year: VT-27 is January to June 2027, HT-27 is July \
                                    to December"
                },
                "kind": {
                    "type": "array",
                    "items": { "type": "string", "enum": ["match", "cup", "practice", "event"] }
                },
                "origin": { "type": "string", "enum": ["svenskalag", "manual"] },
                "club": { "type": "boolean", "description": "Whether club events are listed" },
                "limit": {
                    "type": "integer",
                    "minimum": 1,
                    "maximum": MOST,
                    "description": "The most events to give; 50 without it"
                }
            }
        }),
        PERMISSION,
        list,
    )
    .read_only()
}

#[derive(Deserialize)]
#[serde(crate = "skali_module_api::serde")]
struct ListEvents {
    #[serde(default)]
    team: Vec<String>,
    #[serde(default)]
    kind: Vec<String>,
    from: Option<String>,
    to: Option<String>,
    season: Option<String>,
    origin: Option<String>,
    club: Option<bool>,
    limit: Option<i64>,
}

async fn list(ctx: Ctx, arguments: Value) -> ToolResult {
    let arguments: ListEvents = parsed(arguments)?;
    let asked = Asked {
        teams: arguments.team,
        kinds: arguments.kind,
        origin: arguments.origin.filter(|origin| !origin.is_empty()),
        club: arguments.club.map(|club| club.to_string()),
        ..listing(
            &ctx,
            arguments.season,
            arguments.from,
            arguments.to,
            arguments.limit,
        )
    };
    let page = api::events(&ctx, asked).await.map_err(refusal)?;
    given_back(&page.events)
}

/// What both lists ask for alike: the period, which starts today unless a
/// season or a first day says otherwise, and the size.
fn listing(
    ctx: &Ctx,
    season: Option<String>,
    from: Option<String>,
    to: Option<String>,
    limit: Option<i64>,
) -> Asked {
    let given = |value: Option<String>| value.filter(|value| !value.is_empty());
    let season = given(season);
    let from = given(from).or_else(|| season.is_none().then(|| zone::today(ctx).to_string()));
    Asked {
        season,
        from,
        to: given(to),
        limit: Some(limit.unwrap_or(DEFAULT_EVENTS).to_string()),
        ..Asked::default()
    }
}

fn refusal(error: ReadError) -> String {
    match error {
        ReadError::DateInvalid => "from and to are days, as 2027-08-31".to_string(),
        ReadError::SeasonInvalid => "season is a half year, as VT-27 or HT-27".to_string(),
        ReadError::KindInvalid => "kind is match, cup, practice or event".to_string(),
        ReadError::OriginInvalid => "origin is svenskalag or manual".to_string(),
        ReadError::LimitInvalid => format!("limit is from 1 to {MOST}"),
        // The tool writes these two itself, or does not take them
        ReadError::ClubInvalid
        | ReadError::ClashesInvalid
        | ReadError::OtherHallsInvalid
        | ReadError::LinkInvalid
        | ReadError::NoCoachInvalid
        | ReadError::RequestsInvalid
        | ReadError::OffsetInvalid
        | ReadError::TeamMissing
        | ReadError::Database => "the events could not be read".to_string(),
    }
}

pub fn list_calendar_teams() -> Tool {
    Tool::new(
        "list_calendar_teams",
        "List the names of the teams that have events in the organization's calendar, sorted. \
         These are the names list_events takes as team.",
        json!({ "type": "object", "properties": {} }),
        PERMISSION,
        teams,
    )
    .read_only()
}

async fn teams(ctx: Ctx, _arguments: Value) -> ToolResult {
    let teams = events::teams(ctx.db(), None)
        .await
        .map_err(|_| "the teams could not be read".to_string())?;
    given_back(&teams)
}

pub fn list_games() -> Tool {
    Tool::new(
        "list_games",
        "List the games of the organization's calendar, matches and cups, the earliest first, \
         each with its id and its origin (svenskalag when imported, manual when added by hand). \
         Without season and from, the list starts today; with season and no from, at the \
         season's first day. Cancelled games are included, with status cancelled, unless status \
         asks otherwise. The team names are those list_seasons gives.",
        json!({
            "type": "object",
            "properties": {
                "team": {
                    "type": "array",
                    "items": { "type": "string" },
                    "description": "Teams, named as list_seasons gives them; case is ignored"
                },
                "from": { "type": "string", "description": "The first day, as 2027-08-31" },
                "to": { "type": "string", "description": "The last day, as 2027-08-31" },
                "status": { "type": "string", "enum": ["scheduled", "cancelled"] },
                "season": {
                    "type": "string",
                    "description": "A half year: VT-27 is January to June 2027, HT-27 is July \
                                    to December"
                },
                "limit": {
                    "type": "integer",
                    "minimum": 1,
                    "maximum": MOST,
                    "description": "The most games to give; 50 without it"
                }
            }
        }),
        GAMES_PERMISSION,
        games,
    )
    .read_only()
}

#[derive(Deserialize)]
#[serde(crate = "skali_module_api::serde")]
struct ListGames {
    #[serde(default)]
    team: Vec<String>,
    from: Option<String>,
    to: Option<String>,
    season: Option<String>,
    status: Option<String>,
    limit: Option<i64>,
}

/// A game as the tool gives it: the read API's fields, and the name of the
/// season it starts in.
#[derive(Serialize)]
#[serde(crate = "skali_module_api::serde")]
struct Game {
    season: Option<String>,
    #[serde(flatten)]
    game: Listed,
}

async fn games(ctx: Ctx, arguments: Value) -> ToolResult {
    let arguments: ListGames = parsed(arguments)?;
    let status = match arguments.status.as_deref() {
        None | Some("") => None,
        Some("scheduled") => Some(Status::Scheduled),
        Some("cancelled") => Some(Status::Cancelled),
        Some(_) => return Err("status is scheduled or cancelled".to_string()),
    };
    let asked = Asked {
        teams: arguments.team,
        status,
        ..listing(
            &ctx,
            arguments.season,
            arguments.from,
            arguments.to,
            arguments.limit,
        )
    };
    let page = api::games(&ctx, asked).await.map_err(refusal)?;
    let games: Vec<Game> = page
        .events
        .into_iter()
        .map(|game| Game {
            season: season::name(game.starts_at.date_naive()),
            game,
        })
        .collect();
    given_back(&games)
}

pub fn list_game_clashes() -> Tool {
    Tool::new(
        "list_game_clashes",
        "List the coming games that a coach cannot be at, the earliest first, each with its \
         clashes: the mark, the other game and the coaches the two games share. Coach names are \
         only for a logged-in caller. The team names are those list_seasons gives.",
        json!({
            "type": "object",
            "properties": {
                "teams": {
                    "type": "array",
                    "items": { "type": "string" },
                    "description": "Teams, named as list_seasons gives them; case is ignored"
                },
                "coaches": {
                    "type": "array",
                    "items": { "type": "string" },
                    "description": "Coaches, named as the clashes name them; case is ignored. \
                                    The games of their teams are listed, and only their \
                                    clashes are marked. Only for a logged-in caller"
                },
                "group": {
                    "type": "boolean",
                    "description": "With two or more coaches: also group, the games that need \
                                    one of them, each with the suggested coach, who is free, \
                                    who is busy, why a free one is not given it (taken) and \
                                    no_coach where none can take it. Only for \
                                    a logged-in caller"
                },
                "from": { "type": "string", "description": "The first day, as 2027-08-31" },
                "to": { "type": "string", "description": "The last day, as 2027-08-31" }
            }
        }),
        GAMES_PERMISSION,
        game_clashes,
    )
    .read_only()
}

/// The marked games as `list_game_clashes` gives them.
#[derive(Serialize)]
#[serde(crate = "skali_module_api::serde")]
struct GameClashes {
    games: Vec<ClashingGame>,
    /// Only where `group` is asked for.
    #[serde(skip_serializing_if = "Option::is_none")]
    group: Option<group::Group>,
}

#[derive(Serialize)]
#[serde(crate = "skali_module_api::serde")]
struct ClashingGame {
    #[serde(flatten)]
    game: Listed,
    /// The worst of its clashes.
    clash: Mark,
    clashes: Vec<GameClash>,
}

/// One clash of a game, with the other game itself: it need not be among the
/// listed ones.
#[derive(Serialize)]
#[serde(crate = "skali_module_api::serde")]
struct GameClash {
    with: Listed,
    mark: Mark,
    coaches: Vec<String>,
}

#[derive(Deserialize)]
#[serde(crate = "skali_module_api::serde")]
struct ListGameClashes {
    #[serde(default)]
    teams: Vec<String>,
    #[serde(default)]
    coaches: Vec<String>,
    #[serde(default)]
    group: bool,
    from: Option<String>,
    to: Option<String>,
}

async fn game_clashes(ctx: Ctx, arguments: Value) -> ToolResult {
    let arguments: ListGameClashes = parsed(arguments)?;
    // As the query of the page: an empty text is as if it were not there
    let given = |values: Vec<String>| values.into_iter().filter(|value| !value.is_empty());
    let coaches: Vec<String> = given(arguments.coaches).collect();
    // Coach names never reach a caller who isn't logged in, so neither can
    // they pick one (ADR 0036 §5)
    let named = ctx.actor().user().is_some();
    if !named && (arguments.group || !coaches.is_empty()) {
        return Err(
            "coaches and group are only for a logged-in caller, as coach names are given to \
             no one else"
                .to_string(),
        );
    }
    let asked = Asked {
        teams: given(arguments.teams).collect(),
        coaches,
        without_kept_links: true,
        from: arguments.from.filter(|from| !from.is_empty()),
        to: arguments.to.filter(|to| !to.is_empty()),
        ..Asked::default()
    };
    let Found {
        events,
        mut marked,
        listed,
        group,
        ..
    } = api::found(&ctx, asked).await.map_err(refusal)?;
    let group = match (arguments.group, group) {
        (false, _) => None,
        (true, None) => return Err("group needs two or more coaches, named in coaches".to_string()),
        (true, group) => group,
    };
    let by_id: HashMap<i64, Listed> = events.into_iter().map(|game| (game.id, game)).collect();
    let games = listed
        .into_iter()
        .filter_map(|game| {
            let marked = marked.remove(&game.id)?;
            let clashes = marked.clashes.into_iter().filter_map(|clash| {
                Some(GameClash {
                    with: by_id.get(&clash.with)?.clone(),
                    mark: clash.mark,
                    coaches: if named { clash.coaches } else { Vec::new() },
                })
            });
            Some(ClashingGame {
                clash: marked.mark,
                clashes: clashes.collect(),
                game,
            })
        })
        .collect();
    given_back(&GameClashes { games, group })
}

pub fn list_seasons() -> Tool {
    Tool::new(
        "list_seasons",
        "List the seasons that have games in the organization's calendar, the latest first: \
         half years, of each its name, first and last day, and the teams that have games in it. \
         These are the names list_games takes as season and team.",
        json!({ "type": "object", "properties": {} }),
        GAMES_PERMISSION,
        seasons,
    )
    .read_only()
}

async fn seasons(ctx: Ctx, _arguments: Value) -> ToolResult {
    let seasons = api::game_seasons(&ctx)
        .await
        .map_err(|_| "the seasons could not be read".to_string())?;
    given_back(&seasons)
}

pub fn list_weekend_home_games() -> Tool {
    Tool::new(
        "list_weekend_home_games",
        "List the home games of one weekend, grouped by day; next weekend without weekend. A \
         home game is one played at the club's home venues. Cancelled games are included, with \
         status cancelled, and all-day entries, such as cups, are marked all_day. teams are the \
         club's own teams, two for a game between them. A game with empty teams is between two \
         other clubs: it is given with host, at home, and opponent, away, null when not known, \
         and neither is the club's team. For away games and other days, use list_games.",
        json!({
            "type": "object",
            "properties": {
                "weekend": {
                    "type": "string",
                    "description": "Any date in the weekend, as 2027-02-06; a weekday gives \
                                    the coming one. Without it, next weekend"
                }
            }
        }),
        GAMES_PERMISSION,
        home_games,
    )
    .read_only()
}

/// The home games of a weekend as the tool gives them.
#[derive(Serialize)]
#[serde(crate = "skali_module_api::serde")]
struct HomeWeekend {
    saturday: NaiveDate,
    sunday: NaiveDate,
    days: Vec<HomeDay>,
}

#[derive(Serialize)]
#[serde(crate = "skali_module_api::serde")]
struct HomeDay {
    date: NaiveDate,
    games: Vec<HomeGame>,
}

#[derive(Serialize)]
#[serde(crate = "skali_module_api::serde")]
struct HomeGame {
    starts_at: DateTime<FixedOffset>,
    ends_at: Option<DateTime<FixedOffset>>,
    venue: String,
    teams: Vec<String>,
    /// Told only of a game without one of the club's teams, also when it is
    /// not known.
    #[serde(skip_serializing_if = "Option::is_none")]
    host: Option<Option<String>>,
    opponent: Option<String>,
    series: Option<String>,
    status: Status,
    all_day: bool,
}

#[derive(Deserialize)]
#[serde(crate = "skali_module_api::serde")]
struct ListWeekendHomeGames {
    weekend: Option<String>,
}

/// The date `weekend` names, of a year the database can compare with.
fn weekend_date(written: &str) -> Result<NaiveDate, String> {
    written
        .parse::<NaiveDate>()
        .ok()
        .filter(|date| (1..=9999).contains(&date.year()))
        .ok_or_else(|| "weekend is a date, as 2027-02-06".to_string())
}

async fn home_games(ctx: Ctx, arguments: Value) -> ToolResult {
    let ListWeekendHomeGames { weekend } = parsed(arguments)?;
    let date = weekend.as_deref().map(weekend_date).transpose()?;
    let unread = |_| "the games could not be read".to_string();
    let venues = settings::load(ctx.db(), crate::post::names::in_force(&ctx))
        .await
        .map_err(unread)?
        .home_venues;
    if venues.is_empty() {
        return Err(
            "no home venues are saved, so home games cannot be told apart; an admin sets \
             the home venues on the Text and venues tab of the Weekend post settings"
                .to_string(),
        );
    }
    let (saturday, sunday) = post::weekend_of(&ctx, date);
    let games = post::games(&ctx, saturday, sunday).await.map_err(unread)?;
    let home = games
        .into_iter()
        .map(Input::from)
        .filter(|game| is_home(&game.venue, &venues))
        .collect();
    let days = by_day(home)
        .into_iter()
        .map(|day| HomeDay {
            date: day.date,
            games: day.games.into_iter().map(home_game).collect(),
        })
        .collect();
    given_back(&HomeWeekend {
        saturday,
        sunday,
        days,
    })
}

fn home_game(game: rows::HomeGame) -> HomeGame {
    let teams = game.teams();
    let (host, opponent) = game.sides();
    let entry = game.entry;
    HomeGame {
        starts_at: entry.starts_at,
        ends_at: entry.ends_at,
        venue: entry.venue,
        host: teams.is_empty().then_some(host),
        teams,
        opponent,
        series: entry.series,
        status: entry.status,
        all_day: entry.all_day,
    }
}

fn parsed<T: DeserializeOwned>(arguments: Value) -> Result<T, String> {
    serde_json::from_value(arguments)
        .map_err(|error| format!("the arguments are not as the tool takes them: {error}"))
}

fn given_back(result: &impl Serialize) -> ToolResult {
    serde_json::to_value(result).map_err(|error| error.to_string())
}
