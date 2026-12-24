//! The MCP tools a module offers to an LLM (ADR 0020).

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use serde_json::Value;

use crate::Ctx;

/// What a tool call ends with: the result for the caller, or why it failed.
/// Over MCP a result that is a string is given as it is, any other as JSON.
pub type ToolResult = Result<Value, String>;

type Handler = dyn Fn(Ctx, Value) -> Pin<Box<dyn Future<Output = ToolResult> + Send>> + Send + Sync;

/// One MCP tool of a module. It cannot be made without the permission that
/// guards it; skali checks that permission before the tool runs.
#[derive(Clone)]
pub struct Tool {
    /// The name it is called by, without the module id: all modules of a
    /// build share the names.
    pub name: String,
    /// What the tool does, for the LLM to read.
    pub description: String,
    /// The arguments it takes, as JSON Schema. `next_part` is taken: over
    /// MCP, skali adds it for a result that comes in parts, and the tool
    /// never gets it.
    pub input_schema: Value,
    /// One of the module's own actions, named without the module id.
    pub permission: String,
    /// The MCP read-only annotation: the tool changes nothing.
    pub read_only: bool,
    handler: Arc<Handler>,
}

impl Tool {
    /// `handler` gets the context of the caller and the arguments of the call.
    pub fn new<H, F>(
        name: impl Into<String>,
        description: impl Into<String>,
        input_schema: Value,
        permission: impl Into<String>,
        handler: H,
    ) -> Self
    where
        H: Fn(Ctx, Value) -> F + Send + Sync + 'static,
        F: Future<Output = ToolResult> + Send + 'static,
    {
        Tool {
            name: name.into(),
            description: description.into(),
            input_schema,
            permission: permission.into(),
            read_only: false,
            handler: Arc::new(move |ctx, args| Box::pin(handler(ctx, args))),
        }
    }

    /// Marks the tool as one that changes nothing.
    pub fn read_only(mut self) -> Self {
        self.read_only = true;
        self
    }

    /// Runs the handler, for skali to call once the permission holds.
    pub async fn call(&self, ctx: Ctx, args: Value) -> ToolResult {
        (self.handler)(ctx, args).await
    }
}

impl std::fmt::Debug for Tool {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Tool")
            .field("name", &self.name)
            .field("permission", &self.permission)
            .finish_non_exhaustive()
    }
}

/// Two tools are the same when they declare the same things; handlers
/// cannot be compared.
impl PartialEq for Tool {
    fn eq(&self, other: &Self) -> bool {
        (
            &self.name,
            &self.description,
            &self.input_schema,
            &self.permission,
            self.read_only,
        ) == (
            &other.name,
            &other.description,
            &other.input_schema,
            &other.permission,
            other.read_only,
        )
    }
}

impl Eq for Tool {}
