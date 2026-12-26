//! The module's MCP tools: how an LLM reads the calendar (ADR 0020).

use chrono::Utc;
use skali_module_api::serde::{de::DeserializeOwned, Deserialize, Serialize};
use skali_module_api::serde_json::{self, json, Value};
use skali_module_api::{Ctx, Tool, ToolResult};

use crate::api::{self, Asked, ReadError, MOST};
use crate::{events, zone};

/// The permission the tools take.
const PERMISSION: &str = "read";

/// How many events `list_events` gives without a `limit`.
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
    let given = |value: Option<String>| value.filter(|value| !value.is_empty());
    let season = given(arguments.season);
    let from = given(arguments.from).or_else(|| {
        season
            .is_none()
            .then(|| zone::today(Utc::now()).to_string())
    });
    let asked = Asked {
        teams: arguments.team,
        kinds: arguments.kind,
        season,
        from,
        to: given(arguments.to),
        origin: given(arguments.origin),
        club: arguments.club.map(|club| club.to_string()),
        limit: Some(arguments.limit.unwrap_or(DEFAULT_EVENTS).to_string()),
        ..Asked::default()
    };
    let page = api::events(&ctx, asked).await.map_err(refusal)?;
    given_back(&page.events)
}

fn refusal(error: ReadError) -> String {
    match error {
        ReadError::DateInvalid => "from and to are days, as 2027-08-31".to_string(),
        ReadError::SeasonInvalid => "season is a half year, as VT-27 or HT-27".to_string(),
        ReadError::KindInvalid => "kind is match, cup, practice or event".to_string(),
        ReadError::OriginInvalid => "origin is svenskalag or manual".to_string(),
        ReadError::LimitInvalid => format!("limit is from 1 to {MOST}"),
        // The tool writes these two itself, or does not take them
        ReadError::ClubInvalid | ReadError::OffsetInvalid | ReadError::Database => {
            "the events could not be read".to_string()
        }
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
    let teams = events::teams(ctx.db())
        .await
        .map_err(|_| "the teams could not be read".to_string())?;
    given_back(&teams)
}

fn parsed<T: DeserializeOwned>(arguments: Value) -> Result<T, String> {
    serde_json::from_value(arguments)
        .map_err(|error| format!("the arguments are not as the tool takes them: {error}"))
}

fn given_back(result: &impl Serialize) -> ToolResult {
    serde_json::to_value(result).map_err(|error| error.to_string())
}
