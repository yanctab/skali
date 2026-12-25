//! The module's MCP tool: how an LLM reads the teams (ADR 0020).

use skali_module_api::serde::Deserialize;
use skali_module_api::serde_json::{self, json, Value};
use skali_module_api::{Ctx, Tool, ToolResult};

use crate::api;

pub fn list_teams() -> Tool {
    Tool::new(
        "list_teams",
        "List the organization's teams, of each its name, group, coaches and practices. The \
         practices are the regular weekly times, not single dates: a cancelled practice does \
         not show.",
        json!({
            "type": "object",
            "properties": {
                "team": {
                    "type": "string",
                    "description": "Only teams whose name contains this, ignoring case"
                },
                "coach": {
                    "type": "string",
                    "description": "Only teams with a coach whose name contains this, ignoring case"
                }
            }
        }),
        "read",
        teams,
    )
    .read_only()
}

#[derive(Deserialize)]
#[serde(crate = "skali_module_api::serde")]
struct ListTeams {
    team: Option<String>,
    coach: Option<String>,
}

/// The teams as `GET /teams` gives them, narrowed by the arguments.
async fn teams(ctx: Ctx, arguments: Value) -> ToolResult {
    let ListTeams { team, coach } = serde_json::from_value(arguments)
        .map_err(|error| format!("the arguments are not as the tool takes them: {error}"))?;
    let mut teams = api::read_teams(&ctx)
        .await
        .map_err(|_| "the teams could not be read".to_string())?;
    if let Some(part) = team {
        teams.retain(|team| contains(&team.name, &part));
    }
    if let Some(part) = coach {
        teams.retain(|team| team.coaches.iter().any(|c| contains(&c.name, &part)));
    }
    serde_json::to_value(teams).map_err(|error| error.to_string())
}

/// Whether `name` contains `part`, ignoring case, also of letters such as Å.
fn contains(name: &str, part: &str) -> bool {
    name.to_lowercase().contains(&part.to_lowercase())
}
