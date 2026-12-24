//! The module's MCP tools: how an LLM reads the game schedule (ADR 0020).

use chrono::{DateTime, NaiveDate};
use chrono_tz::Tz;
use skali_module_api::serde::{de::DeserializeOwned, Deserialize, Serialize};
use skali_module_api::serde_json::{self, json, Value};
use skali_module_api::{Ctx, Tool, ToolResult};

use crate::api::{self, Asked, ListedSeason, ReadError};
use crate::games::{self, Listed};
use crate::source::{Kind, Status};

/// The permission both tools take.
const PERMISSION: &str = "read";

/// How many games `list_games` gives without a `limit`, and at most.
const DEFAULT_GAMES: i64 = 50;
const MOST_GAMES: i64 = 200;

pub fn list_games() -> Tool {
    Tool::new(
        "list_games",
        "List the organization's games, the earliest first. Without season and from, the list \
         starts today; with season and no from, at the season's first day. Cancelled games are \
         included, with status cancelled, unless status asks otherwise. The team names are \
         those list_seasons gives.",
        json!({
            "type": "object",
            "properties": {
                "team": {
                    "type": "string",
                    "description": "A team, named as list_seasons gives it; case is ignored"
                },
                "from": { "type": "string", "description": "The first day, as 2027-08-31" },
                "to": { "type": "string", "description": "The last day, as 2027-08-31" },
                "status": { "type": "string", "enum": ["scheduled", "cancelled"] },
                "season": {
                    "type": "string",
                    "description": "A season, named as list_seasons gives it"
                },
                "limit": {
                    "type": "integer",
                    "minimum": 1,
                    "maximum": 200,
                    "description": "The most games to give; 50 without it"
                }
            }
        }),
        PERMISSION,
        games,
    )
    .read_only()
}

#[derive(Deserialize)]
#[serde(crate = "skali_module_api::serde")]
struct ListGames {
    #[serde(flatten)]
    asked: Asked,
    limit: Option<i64>,
}

/// A game as the tool gives it: under the read API's names, but with the
/// season's name and no ids, which mean nothing to an LLM.
#[derive(Serialize)]
#[serde(crate = "skali_module_api::serde")]
struct Game {
    season: String,
    team: String,
    kind: Kind,
    title: String,
    home: Option<String>,
    away: Option<String>,
    series: Option<String>,
    venue: String,
    starts_at: DateTime<Tz>,
    ends_at: DateTime<Tz>,
    all_day: bool,
    gathers_at: DateTime<Tz>,
    status: Status,
}

async fn games(ctx: Ctx, arguments: Value) -> ToolResult {
    let ListGames { mut asked, limit } = parsed(arguments)?;
    let limit = limit.unwrap_or(DEFAULT_GAMES);
    if !(1..=MOST_GAMES).contains(&limit) {
        return Err(format!("limit is from 1 to {MOST_GAMES}"));
    }
    let seasons = api::read_seasons(&ctx)
        .await
        .map_err(|error| error.to_string())?;
    if asked.from.as_deref().unwrap_or_default().is_empty() {
        asked.from = first_day(&seasons, asked.season.as_deref());
    }
    let games = api::read_games(&ctx, asked).await.map_err(refusal)?;
    let games: Vec<Game> = games
        .into_iter()
        .take(limit as usize)
        .map(|game| named(game, &seasons))
        .collect();
    given(&games)
}

/// Where a list without `from` starts: at the first day of the season that
/// is asked for, or today. None for a name no season has, which the read
/// refuses.
fn first_day(seasons: &[ListedSeason], season: Option<&str>) -> Option<String> {
    let Some(name) = season.filter(|name| !name.is_empty()) else {
        return Some(api::today().to_string());
    };
    seasons
        .iter()
        .find(|season| season.name == name)
        .map(|season| season.starts_on.to_string())
}

fn named(game: Listed, seasons: &[ListedSeason]) -> Game {
    let season = seasons.iter().find(|season| season.id == game.season_id);
    Game {
        // Empty only for a season made between the two reads
        season: season.map(|season| season.name.clone()).unwrap_or_default(),
        team: game.team,
        kind: game.kind,
        title: game.title,
        home: game.home,
        away: game.away,
        series: game.series,
        venue: game.venue,
        starts_at: game.starts_at,
        ends_at: game.ends_at,
        all_day: game.all_day,
        gathers_at: game.gathers_at,
        status: game.status,
    }
}

fn refusal(error: ReadError) -> String {
    match error {
        ReadError::DateInvalid => "from and to are days, as 2027-08-31",
        ReadError::StatusInvalid => "status is scheduled or cancelled",
        ReadError::SeasonUnknown => "no season has that name; list_seasons gives the names",
        ReadError::Database => "the games could not be read",
    }
    .to_string()
}

pub fn list_seasons() -> Tool {
    Tool::new(
        "list_seasons",
        "List the seasons of the games, the latest first, of each its name, first and last day, \
         and the teams that have games in it. These are the names list_games takes as season \
         and team.",
        json!({ "type": "object", "properties": {} }),
        PERMISSION,
        seasons,
    )
    .read_only()
}

/// A season as the tool gives it: no id, and the teams that have games in it.
#[derive(Serialize)]
#[serde(crate = "skali_module_api::serde")]
struct Season {
    name: String,
    starts_on: NaiveDate,
    ends_on: NaiveDate,
    teams: Vec<String>,
}

async fn seasons(ctx: Ctx, _arguments: Value) -> ToolResult {
    let seasons = api::read_seasons(&ctx)
        .await
        .map_err(|error| error.to_string())?;
    let mut listed = Vec::new();
    for season in seasons {
        let teams = games::teams(ctx.db(), season.id)
            .await
            .map_err(|error| error.to_string())?;
        listed.push(Season {
            name: season.name,
            starts_on: season.starts_on,
            ends_on: season.ends_on,
            teams,
        });
    }
    given(&listed)
}

fn parsed<T: DeserializeOwned>(arguments: Value) -> Result<T, String> {
    serde_json::from_value(arguments)
        .map_err(|error| format!("the arguments are not as the tool takes them: {error}"))
}

fn given(result: &impl Serialize) -> ToolResult {
    serde_json::to_value(result).map_err(|error| error.to_string())
}
