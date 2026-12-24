//! The module's MCP tools: how an LLM reads the library (ADR 0020).

use skali_module_api::serde::{de::DeserializeOwned, Deserialize, Serialize};
use skali_module_api::serde_json::{self, json, Value};
use skali_module_api::{Ctx, Tool, ToolResult};

use crate::{library, search};

/// The permission every tool of the library takes.
const PERMISSION: &str = "read";

pub fn search_context() -> Tool {
    Tool::new(
        "search_context",
        "Search the organization's library: the text of its own public web pages. Gives the \
         matching pages, the best first, each once, with its page_id, title, heading_path, an \
         extract of the text around the match, the source url, when it was fetched and last \
         changed, and stale: true when the page may be out of date. The words are Swedish or as \
         on the site; all must match, and \"a phrase\", or and -word work. Always give the \
         source url, and read a whole page with get_document.",
        json!({
            "type": "object",
            "properties": {
                "query": { "type": "string", "description": "The words to search for" },
                "section": {
                    "type": "string",
                    "description": "Search only this section, named as list_documents gives it"
                },
                "limit": {
                    "type": "integer",
                    "minimum": 1,
                    "maximum": 20,
                    "description": "The most pages to give; 8 without it"
                }
            },
            "required": ["query"]
        }),
        PERMISSION,
        search_library,
    )
}

#[derive(Deserialize)]
#[serde(crate = "skali_module_api::serde")]
struct Search {
    query: String,
    section: Option<String>,
    limit: Option<u32>,
}

async fn search_library(ctx: Ctx, arguments: Value) -> ToolResult {
    let wanted: Search = parsed(arguments)?;
    let section = wanted.section.as_deref();
    let hits = search::pages(ctx.db(), &wanted.query, section, wanted.limit)
        .await
        .map_err(|error| error.to_string())?;
    given(&hits)
}

pub fn list_documents() -> Tool {
    Tool::new(
        "list_documents",
        "List the pages of the organization's library, without their text: of each its id, \
         title, source url, section, and when it was fetched and last changed. Read one with \
         get_document, and always give its source url.",
        json!({
            "type": "object",
            "properties": {
                "section": { "type": "string", "description": "List only this section" }
            }
        }),
        PERMISSION,
        list_library,
    )
}

#[derive(Deserialize)]
#[serde(crate = "skali_module_api::serde")]
struct List {
    section: Option<String>,
}

async fn list_library(ctx: Ctx, arguments: Value) -> ToolResult {
    let wanted: List = parsed(arguments)?;
    let documents = library::documents(ctx.db(), wanted.section.as_deref())
        .await
        .map_err(|error| error.to_string())?;
    given(&documents)
}

fn parsed<T: DeserializeOwned>(arguments: Value) -> Result<T, String> {
    serde_json::from_value(arguments)
        .map_err(|error| format!("the arguments are not as the tool takes them: {error}"))
}

fn given(result: &impl Serialize) -> ToolResult {
    serde_json::to_value(result).map_err(|error| error.to_string())
}
