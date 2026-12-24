//! The module's MCP tools: how an LLM reads the game schedule (ADR 0020).

use skali_module_api::serde_json::{json, Value};
use skali_module_api::{Ctx, Tool, ToolResult};

/// The permission both tools take.
const PERMISSION: &str = "read";

pub fn list_games() -> Tool {
    Tool::new(
        "list_games",
        "List the organization's games.",
        json!({ "type": "object", "properties": {} }),
        PERMISSION,
        games,
    )
    .read_only()
}

async fn games(_ctx: Ctx, _arguments: Value) -> ToolResult {
    Ok(json!([]))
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
