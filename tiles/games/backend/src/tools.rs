//! The module's MCP tools: how an LLM reads the game schedule (ADR 0020).

use skali_module_api::serde::{de::DeserializeOwned, Deserialize, Serialize};
use skali_module_api::serde_json::{self, json, Value};
use skali_module_api::{Ctx, Tool, ToolResult};

use crate::api::{self, Asked, ReadError};

/// The permission both tools take.
const PERMISSION: &str = "read";

/// How many games `list_games` gives without a `limit`.
const DEFAULT_GAMES: usize = 50;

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
    limit: Option<usize>,
}

async fn games(ctx: Ctx, arguments: Value) -> ToolResult {
    let ListGames { mut asked, limit } = parsed(arguments)?;
    if asked.from.as_deref().unwrap_or_default().is_empty() {
        asked.from = first_day(&ctx, asked.season.as_deref()).await?;
    }
    let mut games = api::read_games(&ctx, asked).await.map_err(refusal)?;
    games.truncate(limit.unwrap_or(DEFAULT_GAMES));
    given(&games)
}

/// Where a list without `from` starts: at the first day of the season that
/// is asked for, or today. None for a name no season has, which the read
/// refuses.
async fn first_day(ctx: &Ctx, season: Option<&str>) -> Result<Option<String>, String> {
    let Some(name) = season.filter(|name| !name.is_empty()) else {
        return Ok(Some(api::today().to_string()));
    };
    let seasons = api::read_seasons(ctx)
        .await
        .map_err(|error| error.to_string())?;
    Ok(seasons
        .into_iter()
        .find(|season| season.name == name)
        .map(|season| season.starts_on.to_string()))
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
        "List the seasons of the games.",
        json!({ "type": "object", "properties": {} }),
        PERMISSION,
        seasons,
    )
    .read_only()
}

async fn seasons(_ctx: Ctx, _arguments: Value) -> ToolResult {
    Ok(json!([]))
}

fn parsed<T: DeserializeOwned>(arguments: Value) -> Result<T, String> {
    serde_json::from_value(arguments)
        .map_err(|error| format!("the arguments are not as the tool takes them: {error}"))
}

fn given(result: &impl Serialize) -> ToolResult {
    serde_json::to_value(result).map_err(|error| error.to_string())
}
