//! The module's MCP tool: how an LLM reads the teams (ADR 0020).

use skali_module_api::serde_json::{self, json, Value};
use skali_module_api::{Ctx, Tool, ToolResult};

use crate::api;

pub fn list_teams() -> Tool {
    Tool::new(
        "list_teams",
        "List the organization's teams with their coaches and practices.",
        json!({ "type": "object", "properties": {} }),
        "read",
        teams,
    )
}

/// The teams as `GET /teams` gives them.
async fn teams(ctx: Ctx, _arguments: Value) -> ToolResult {
    let teams = api::read_teams(&ctx)
        .await
        .map_err(|_| "the teams could not be read".to_string())?;
    serde_json::to_value(teams).map_err(|error| error.to_string())
}
