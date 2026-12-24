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
        "Search the organization's library: the text of its web pages and uploaded documents. \
         Gives the matching pages, the best first, each once, with its id (which get_document takes), title, \
         heading_path, an extract of the text around the match, the source url, when it was \
         fetched and last changed, stale: true when the page may be out of date, and uploaded: \
         true for an uploaded document, which was uploaded when it says fetched. The url of a \
         document that is published nowhere is empty. The words are Swedish or as in the text; \
         all must match, and \"a phrase\", or and -word work. Always give the source: the source \
         url, or without one the document's title and the date it was changed. Read a whole \
         page with get_document.",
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
    .read_only()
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
        "List the organization's library, its web pages and uploaded documents, without their \
         text: of each its id, title, source url, section, when it was fetched and last changed, \
         and uploaded: true for an uploaded document, which was uploaded when it says fetched. \
         Read one with get_document, and always give the source: the source url, or without one \
         the document's title and the date it was changed.",
        json!({
            "type": "object",
            "properties": {
                "section": { "type": "string", "description": "List only this section" }
            }
        }),
        PERMISSION,
        list_library,
    )
    .read_only()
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

pub fn get_document() -> Tool {
    Tool::new(
        "get_document",
        "Read one of the organization's web pages and uploaded documents as Markdown, headed by \
         its title, source url if it has one, when it was fetched or uploaded, and when it was \
         last changed. Always give the source: the source url, or without one the document's \
         title and the date it was changed. A long page comes in parts.",
        json!({
            "type": "object",
            "properties": {
                "id": {
                    "type": ["integer", "string"],
                    "pattern": "^[0-9]+$",
                    "description": "The id from list_documents or search_context, a number or \
                                    a string of digits"
                }
            },
            "required": ["id"]
        }),
        PERMISSION,
        read_document,
    )
    .read_only()
}

async fn read_document(ctx: Ctx, arguments: Value) -> ToolResult {
    let id = page_id(&arguments["id"])
        .ok_or("`id` must be a page's id, a number or a string of digits, such as 24 or \"24\"")?;
    library::document(ctx.db(), id)
        .await
        .map_err(|error| error.to_string())?
        .map(Value::String)
        .ok_or_else(|| format!("there is no document with id {id}"))
}

/// The id of a page as a client sends it: LLM clients often send a number as a
/// string.
fn page_id(given: &Value) -> Option<i64> {
    match given {
        Value::String(digits) if digits.bytes().all(|byte| byte.is_ascii_digit()) => {
            digits.parse().ok()
        }
        _ => given.as_i64(),
    }
}

fn parsed<T: DeserializeOwned>(arguments: Value) -> Result<T, String> {
    serde_json::from_value(arguments)
        .map_err(|error| format!("the arguments are not as the tool takes them: {error}"))
}

fn given(result: &impl Serialize) -> ToolResult {
    serde_json::to_value(result).map_err(|error| error.to_string())
}
