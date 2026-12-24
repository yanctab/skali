//! The MCP tools of the modules (ADR 0020): over MCP at `/mcp`, and from
//! the command line with `skali mcp list|call`.

use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use std::time::Instant;

use axum::body::Body;
use axum::extract::{ConnectInfo, Request, State};
use axum::http::{header, StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use axum::Extension;
use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, Implementation,
    ListToolsResult, MetaObject, PaginatedRequestParams, ServerCapabilities, ServerConfig,
    ToolAnnotations,
};
use rmcp::service::{RequestContext, RoleServer};
use rmcp::transport::streamable_http_server::session::local::LocalSessionManager;
use rmcp::transport::streamable_http_server::{StreamableHttpServerConfig, StreamableHttpService};
use rmcp::{ErrorData as McpError, ServerHandler};
use skali_module_api::{Module, Refused, Tool, ToolResult};

use crate::auth::csrf::origin_of;
use crate::auth::Principal;
use crate::commands::account;
use crate::http::{context, ApiError, AppState};
use crate::mcp_limit::{self, Limiter};
use crate::mcp_settings;

/// The most bytes of a result one answer carries; a longer one comes in parts.
const PART_BYTES: usize = 30_000;

/// The argument that asks for a later part of a result. It is the service's
/// own: a tool neither declares it nor gets it.
const NEXT_PART: &str = "next_part";

/// How many characters of a call's arguments are logged.
const LOGGED_ARGUMENTS: usize = 200;

/// What answers the MCP requests of one HTTP request.
#[derive(Clone)]
struct McpServer {
    state: AppState,
    /// Whether anonymous callers may call anything.
    anonymous: bool,
    name: String,
    instructions: String,
    /// The address the request came from, and its `User-Agent`.
    address: Option<IpAddr>,
    user_agent: String,
}

impl McpServer {
    /// The tools the caller may call. Every caller is anonymous until login
    /// over MCP exists (ADR 0020 §3), so a session cookie counts for nothing.
    async fn tools(&self) -> Vec<(&Module, &Tool)> {
        if !self.anonymous {
            return Vec::new();
        }
        visible_tools(&self.state, &Principal::Anonymous).await
    }

    /// Runs the tool, when the caller may call it.
    async fn run(&self, name: &str, args: serde_json::Value) -> Result<ToolResult, McpError> {
        let (module, tool) = self
            .tools()
            .await
            .into_iter()
            .find(|(_, tool)| tool.name == name)
            .ok_or_else(|| unknown_tool(name))?;
        let ctx = context(
            self.state.clone(),
            Principal::Anonymous,
            module.id.clone(),
            &tool.permission,
            self.address,
        )
        .await
        .map_err(|_| unknown_tool(name))?;
        Ok(tool.call(ctx, args).await)
    }
}

impl ServerHandler for McpServer {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new(
                self.name.clone(),
                env!("CARGO_PKG_VERSION"),
            ))
            .with_instructions(self.instructions.clone())
    }

    async fn list_tools(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, McpError> {
        let tools = self.tools().await.into_iter().map(|(_, tool)| listed(tool));
        Ok(ListToolsResult::with_all_items(tools.collect()))
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, McpError> {
        let mut args = request.arguments.unwrap_or_default();
        let logged = shortened(&serde_json::Value::Object(args.clone()).to_string());
        let marker = args.remove(NEXT_PART);
        let outcome = self
            .run(&request.name, serde_json::Value::Object(args))
            .await;
        let outcome = outcome.map(|result| match result {
            // Text is given as it is, not quoted as JSON
            Ok(serde_json::Value::String(text)) => (text, false),
            Ok(result) => (result.to_string(), false),
            Err(error) => (error, true),
        });
        // A client names itself in `_meta`, or else only in `User-Agent`
        let client = context.meta.client_info().map(|info| info.name);
        tracing::info!(
            entry = "mcp",
            tool = %request.name,
            arguments = %logged,
            result_size = outcome.as_ref().map_or(0, |(text, _)| text.len()),
            client = %client.as_deref().unwrap_or(&self.user_agent),
            actor = "anonymous",
            address = %self.address.map(|ip| ip.to_string()).unwrap_or_default(),
            "MCP call"
        );
        let (text, failed) = outcome?;
        let (part, next) = part(&text, marker.as_ref())?;
        let mut content = vec![ContentBlock::text(part)];
        let mut meta = MetaObject::new();
        if let Some(next) = next {
            content.push(ContentBlock::text(format!(
                "This is not the whole result. For the next part, call `{}` again with the \
                 same arguments and `{NEXT_PART}` set to \"{next}\".",
                request.name
            )));
            meta.0
                .insert(NEXT_PART.to_string(), next.to_string().into());
        }
        let result = if failed {
            CallToolResult::error(content)
        } else {
            CallToolResult::success(content)
        };
        Ok(result
            .with_meta((!meta.0.is_empty()).then_some(meta))
            .into())
    }
}

/// The part of `text` that `marker` asks for, the first without one, and the
/// marker of the part after it. A marker is where its part begins.
fn part<'a>(
    text: &'a str,
    marker: Option<&serde_json::Value>,
) -> Result<(&'a str, Option<usize>), McpError> {
    let start = match marker {
        None => Some(0),
        Some(marker) => marker
            .as_str()
            .and_then(|marker| marker.parse().ok())
            .filter(|start| *start < text.len() && text.is_char_boundary(*start)),
    };
    let start = start
        .ok_or_else(|| McpError::invalid_params("there is no such part of the result", None))?;
    let end = text.floor_char_boundary(start + PART_BYTES);
    Ok((&text[start..end], (end < text.len()).then_some(end)))
}

/// The start of a call's arguments, as much as the log keeps.
fn shortened(arguments: &str) -> String {
    match arguments.char_indices().nth(LOGGED_ARGUMENTS) {
        Some((end, _)) => format!("{}…", &arguments[..end]),
        None => arguments.to_string(),
    }
}

/// A tool as `tools/list` gives it.
fn listed(tool: &Tool) -> rmcp::model::Tool {
    let mut schema = tool.input_schema.as_object().cloned().unwrap_or_default();
    // A client that holds to the schema has to find the argument in it
    let properties = schema
        .entry("properties")
        .or_insert_with(|| serde_json::json!({}));
    if let Some(properties) = properties.as_object_mut() {
        let marker = serde_json::json!({
            "type": "string",
            "description": "For a result that comes in parts: the marker of the next part. \
                Leave it out in a first call.",
        });
        properties.insert(NEXT_PART.to_string(), marker);
    }
    rmcp::model::Tool::new(tool.name.clone(), tool.description.clone(), schema)
        .with_annotations(ToolAnnotations::new().read_only(tool.read_only))
}

/// What a caller gets for a tool there is none of, and for one it may not
/// call, so that the two look alike.
fn unknown_tool(name: &str) -> McpError {
    McpError::invalid_params(format!("there is no tool '{name}'"), None)
}

/// `/mcp`: streamable HTTP, without sessions. The settings are read for each
/// request, so that a change takes effect at once.
pub(crate) async fn serve(
    State(state): State<AppState>,
    Extension(limiter): Extension<Arc<Limiter>>,
    request: Request,
) -> Response {
    // A request made in a test may have no peer, and so no address
    let address = request
        .extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .map(|peer| state.config.client_ip(request.headers(), peer.0));
    let settings = match mcp_settings::load(&state.pool).await {
        Ok(settings) => settings,
        Err(error) => {
            tracing::error!(%error, "could not load the MCP settings");
            return StatusCode::INTERNAL_SERVER_ERROR.into_response();
        }
    };
    // Stored within 10 to 600
    let limit = settings.requests_per_minute.unsigned_abs();
    if !limiter.admit(address, Instant::now(), limit) {
        let wait = mcp_limit::WINDOW.as_secs().to_string();
        return (StatusCode::TOO_MANY_REQUESTS, [(header::RETRY_AFTER, wait)]).into_response();
    }
    if !settings.enabled {
        return StatusCode::NOT_FOUND.into_response();
    }
    // A browser names the site whose page asks; an MCP client names none
    let origin = request.headers().get(header::ORIGIN);
    if origin
        .is_some_and(|origin| origin.as_bytes() != origin_of(&state.config.public_url).as_bytes())
    {
        return ApiError::cross_site().into_response();
    }
    // skali cannot check it, and answering as anonymous would look like a
    // login that worked
    if request.headers().contains_key(header::AUTHORIZATION) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let name = settings.effective_name(&state.layout).to_string();
    let server = McpServer {
        instructions: settings.effective_instructions(&name),
        name,
        anonymous: settings.anonymous,
        address,
        user_agent: request
            .headers()
            .get(header::USER_AGENT)
            .and_then(|agent| agent.to_str().ok())
            .unwrap_or_default()
            .to_string(),
        state: state.clone(),
    };
    let config = StreamableHttpServerConfig::default()
        .with_legacy_session_mode(false)
        .with_json_response(true)
        .with_allowed_hosts(allowed_hosts(&state.config.public_url));
    StreamableHttpService::new(
        move || Ok(server.clone()),
        Arc::new(LocalSessionManager::default()),
        config,
    )
    .handle(request)
    .await
    .map(Body::new)
}

/// The `Host` headers `/mcp` answers to, against DNS rebinding: the
/// deployment's own and the local ones.
fn allowed_hosts(public_url: &str) -> Vec<String> {
    let own = public_url
        .parse::<Uri>()
        .ok()
        .and_then(|url| url.authority().map(ToString::to_string));
    ["localhost", "127.0.0.1", "::1"]
        .map(String::from)
        .into_iter()
        .chain(own)
        .collect()
}

/// The tools `principal` may call: the same check as for a route.
pub(crate) async fn visible_tools<'a>(
    state: &'a AppState,
    principal: &Principal,
) -> Vec<(&'a Module, &'a Tool)> {
    let mut visible = Vec::new();
    for module in state.modules.iter() {
        for tool in &module.tools {
            let allowed = context(
                state.clone(),
                principal.clone(),
                module.id.clone(),
                &tool.permission,
                None,
            )
            .await
            .is_ok();
            if allowed {
                visible.push((module, tool));
            }
        }
    }
    visible
}

/// Who calls from the command line: the user with the email `acting`, or
/// without one an anonymous caller.
async fn caller(state: &AppState, acting: Option<&str>) -> Result<Principal, String> {
    match acting {
        Some(email) => account(&state.pool, email).await,
        None => Ok(Principal::Anonymous),
    }
}

/// `skali mcp list`: the tools the caller may call, as JSON.
pub(crate) async fn list(state: &AppState, acting: Option<&str>) -> Result<String, String> {
    let principal = caller(state, acting).await?;
    let tools: Vec<serde_json::Value> = visible_tools(state, &principal)
        .await
        .into_iter()
        .map(|(_, tool)| {
            serde_json::json!({
                "name": tool.name,
                "description": tool.description,
                "input_schema": tool.input_schema,
                "read_only": tool.read_only,
            })
        })
        .collect();
    serde_json::to_string_pretty(&tools).map_err(|error| error.to_string())
}

/// `skali mcp call`: runs the tool for the caller, when they may call it,
/// and gives its result as JSON.
pub(crate) async fn call(
    state: &AppState,
    acting: Option<&str>,
    name: &str,
    args: &str,
) -> Result<String, String> {
    let (module, tool) = state
        .modules
        .iter()
        .flat_map(|module| module.tools.iter().map(move |tool| (module, tool)))
        .find(|(_, tool)| tool.name == name)
        .ok_or_else(|| format!("there is no tool '{name}'"))?;
    let args = serde_json::from_str(args)
        .map_err(|error| format!("the arguments are not JSON: {error}"))?;
    let principal = caller(state, acting).await?;
    let permission = tool.permission.as_str();
    let ctx = context(
        state.clone(),
        principal,
        module.id.clone(),
        permission,
        None,
    )
    .await
    .map_err(|error| match error.refused() {
        Refused::NotFound => format!("`{name}` is not there: its tile is turned off"),
        _ => format!(
            "{} may not call `{name}`: it takes {}",
            acting.unwrap_or("an anonymous caller"),
            module.permission_name(permission)
        ),
    })?;
    let result = tool.call(ctx, args).await?;
    serde_json::to_string_pretty(&result).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use std::io::Write;
    use std::net::SocketAddr;
    use std::sync::{Arc, Mutex, OnceLock};

    use axum::body::Body;
    use axum::extract::ConnectInfo;
    use axum::http::Request;
    use axum::Router;
    use serde_json::{json, Value};
    use skali_module_api::{Module, Permission, Rule, Tile, Tool};
    use tower::ServiceExt;

    use super::*;
    use crate::auth::{access::Grant, audit, sessions, store};
    use crate::http::router;
    use crate::mcp_settings::{self, McpSettingsChange};
    use crate::testdb::TestDb;

    fn tool(name: &str, permission: &str) -> Tool {
        Tool::new(
            name,
            "Works on notes",
            json!({ "type": "object" }),
            permission,
            |ctx, args| async move {
                Ok(json!({ "args": args, "anonymous": ctx.actor().user().is_none() }))
            },
        )
    }

    /// A module with one tile, a tool anyone may call and one for users.
    fn module(id: &str, tools: [&str; 2]) -> Module {
        Module::new(id)
            .tile(Tile::new(id).available_with(format!("{id}.read")))
            .permissions([
                Permission::new("read", Rule::Public),
                Permission::new("write", Rule::LoggedIn),
            ])
            .tools([tool(tools[0], "read"), tool(tools[1], "write")])
    }

    fn modules() -> Vec<Module> {
        vec![
            module("notes", ["search_notes", "add_note"]),
            module("board", ["search_board", "add_to_board"]),
        ]
    }

    /// `notes` is granted to the public, `board` only to ann.
    async fn app() -> (TestDb, AppState) {
        let db = TestDb::new().await;
        let modules = modules();
        crate::database::migrate_command(Some(&db.url()), &modules)
            .await
            .unwrap();
        let pool = db.pool().await;
        store::record_tiles_seen(&pool, &modules).await.unwrap();
        let ann = store::create_or_get_user(&pool, "ann@club.example", None)
            .await
            .unwrap();
        store::activate(&pool, ann).await.unwrap();
        for (tile, grant) in [("notes", Grant::Public), ("board", Grant::User(ann))] {
            assert!(store::add_grant(&pool, tile, &grant).await.unwrap());
        }
        let state = AppState {
            layout: Arc::new(crate::PanelLayout::of_all(&modules)),
            modules: Arc::new(modules),
            pool,
            config: crate::config::Config {
                public_url: "https://club.example".to_string(),
                environment: crate::config::Environment::Production,
                client_ip_header: None,
            },
        };
        (db, state)
    }

    async fn listed(state: &AppState, acting: Option<&str>) -> Vec<String> {
        let text = list(state, acting).await.unwrap();
        let tools: Vec<Value> = serde_json::from_str(&text).unwrap();
        tools
            .iter()
            .map(|tool| tool["name"].as_str().unwrap().to_string())
            .collect()
    }

    #[tokio::test]
    async fn list_shows_only_the_tools_the_caller_may_call() {
        let (_db, state) = app().await;
        assert_eq!(
            (
                listed(&state, None).await,
                listed(&state, Some("ann@club.example")).await,
            ),
            (
                vec!["search_notes".to_string()],
                ["search_notes", "add_note", "search_board", "add_to_board"]
                    .map(String::from)
                    .to_vec()
            )
        );
    }

    /// The exit code of `skali mcp call <args>` on the database at `url`.
    fn exit_of_call(url: &str, args: &[&str]) -> String {
        let build = crate::Build {
            variant: "test",
            panel: br#"{"name": "Example Club"}"#,
            panel_file: "/repo/panel-test.json",
        };
        let line = [&["skali", "mcp", "call", "--database-url", url][..], args].concat();
        format!("{:?}", crate::run_from(line, build, modules()))
    }

    #[test]
    fn call_runs_the_tool_as_the_caller_and_refuses_one_who_may_not() {
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let (db, result) = runtime.block_on(async {
            let (db, state) = app().await;
            let ann = Some("ann@club.example");
            let result = call(&state, ann, "add_note", r#"{"text": "hi"}"#).await;
            (db, result)
        });
        let url = db.url();
        let printed: Value = serde_json::from_str(&result.unwrap()).unwrap();
        assert_eq!(
            (
                printed,
                exit_of_call(&url, &["add_note", "{}", "--as", "ann@club.example"]),
                exit_of_call(&url, &["add_note", "{}"]),
            ),
            (
                json!({ "args": { "text": "hi" }, "anonymous": false }),
                format!("{:?}", std::process::ExitCode::SUCCESS),
                format!("{:?}", std::process::ExitCode::FAILURE),
            )
        );
        // Dropped on a runtime, which dropping the database needs
        runtime.block_on(async { drop(db) });
    }

    async fn set(state: &AppState, change: McpSettingsChange) {
        let ann = store::create_or_get_user(&state.pool, "ann@club.example", None)
            .await
            .unwrap();
        mcp_settings::change(&state.pool, ann, &change, None)
            .await
            .unwrap();
    }

    fn initialize() -> Value {
        json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
            "protocolVersion": "2025-11-25",
            "capabilities": {},
            "clientInfo": { "name": "test", "version": "1" },
        } })
    }

    /// A JSON-RPC request to `/mcp` through the router, as a client sends it.
    async fn post(state: &AppState, headers: &[(&str, &str)], body: Value) -> (u16, Value) {
        send(&router(state.clone()), "203.0.113.7", headers, body).await
    }

    /// Like `post`, from the address `peer` to a router that keeps what it
    /// remembers between requests.
    async fn send(app: &Router, peer: &str, headers: &[(&str, &str)], body: Value) -> (u16, Value) {
        let mut request = Request::post("/mcp")
            .header("host", "club.example")
            .header("content-type", "application/json")
            .header("accept", "application/json, text/event-stream");
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        let mut request = request.body(Body::from(body.to_string())).unwrap();
        let peer = SocketAddr::new(peer.parse().unwrap(), 4000);
        request.extensions_mut().insert(ConnectInfo(peer));
        let response = app.clone().oneshot(request).await.unwrap();
        let status = response.status().as_u16();
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        (
            status,
            serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        )
    }

    #[tokio::test]
    async fn the_endpoint_answers_404_while_mcp_is_off() {
        let (_db, state) = app().await;
        let off = post(&state, &[], initialize()).await.0;
        set(
            &state,
            McpSettingsChange {
                enabled: Some(true),
                ..Default::default()
            },
        )
        .await;
        let on = post(&state, &[], initialize()).await.0;
        assert_eq!((off, on), (404, 200));
    }

    /// The app with MCP turned on.
    async fn app_with_mcp(anonymous: bool) -> (TestDb, AppState) {
        let (db, state) = app().await;
        let change = McpSettingsChange {
            enabled: Some(true),
            anonymous: Some(anonymous),
            ..Default::default()
        };
        set(&state, change).await;
        (db, state)
    }

    fn request(method: &str, params: Value) -> Value {
        json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params })
    }

    async fn tools_over_mcp(state: &AppState) -> Value {
        let (_, body) = post(state, &[], request("tools/list", json!({}))).await;
        body["result"]["tools"]
            .as_array()
            .map(|tools| tools.iter().map(|tool| tool["name"].clone()).collect())
            .unwrap_or(body)
    }

    async fn call_over_mcp(state: &AppState, tool: &str, arguments: Value) -> Value {
        let params = json!({ "name": tool, "arguments": arguments });
        post(state, &[], request("tools/call", params)).await.1
    }

    #[tokio::test]
    async fn without_anonymous_access_there_are_no_tools_and_a_call_is_refused() {
        let (_db, state) = app_with_mcp(false).await;
        let called = call_over_mcp(&state, "search_notes", json!({})).await;
        assert_eq!(
            (tools_over_mcp(&state).await, &called["error"]["message"]),
            (json!([]), &json!("there is no tool 'search_notes'"))
        );
    }

    #[tokio::test]
    async fn an_anonymous_caller_lists_and_calls_the_tools_open_to_the_public() {
        let (_db, state) = app_with_mcp(true).await;
        let called = call_over_mcp(&state, "search_notes", json!({ "text": "hi" })).await;
        let result: Value = called["result"]["content"][0]["text"]
            .as_str()
            .and_then(|text| serde_json::from_str(text).ok())
            .unwrap_or_default();
        assert_eq!(
            (tools_over_mcp(&state).await, result),
            (
                json!(["search_notes"]),
                json!({ "args": { "text": "hi" }, "anonymous": true })
            )
        );
    }

    #[tokio::test]
    async fn a_request_with_an_authorization_header_is_refused() {
        let (_db, state) = app_with_mcp(true).await;
        let headers = [("authorization", "Bearer abc")];
        let body = request("tools/list", json!({}));
        assert_eq!(post(&state, &headers, body).await.0, 401);
    }

    /// The server name and the instructions `initialize` answers with.
    async fn greeting(state: &AppState) -> (Value, Value) {
        let (_, body) = post(state, &[], initialize()).await;
        let result = &body["result"];
        (
            result["serverInfo"]["name"].clone(),
            result["instructions"].clone(),
        )
    }

    #[tokio::test]
    async fn initialize_gives_the_server_name_and_instructions() {
        let (_db, state) = app_with_mcp(false).await;
        let unset = greeting(&state).await;
        let change = McpSettingsChange {
            server_name: Some("Club context".to_string()),
            instructions: Some("Be brief.".to_string()),
            ..Default::default()
        };
        set(&state, change).await;
        let template = "This is the skali of Example Club. Use `search_context` to find what \
            it knows: its library holds web pages and uploaded documents. Always give the source: \
            the URL, or without one the document's title and the date it was changed. Say when a \
            page is stale, and do not repeat people's names.";
        assert_eq!(
            (unset, greeting(&state).await),
            (
                (json!("Example Club"), json!(template)),
                (json!("Club context"), json!("Be brief."))
            )
        );
    }

    /// A request from the deployment's own origin, as the frontend sends it.
    async fn api(state: &AppState, email: &str, method: &str, body: Value) -> (u16, Value) {
        let user = store::create_or_get_user(&state.pool, email, None)
            .await
            .unwrap();
        let session = sessions::create(&state.pool, user, false, None, None, chrono::Utc::now())
            .await
            .unwrap();
        let request = Request::builder()
            .method(method)
            .uri("/api/admin/mcp")
            .header("origin", "https://club.example")
            .header("cookie", format!("{}={session}", sessions::COOKIE))
            .header("content-type", "application/json")
            .body(Body::from(body.to_string()))
            .unwrap();
        let response = router(state.clone()).oneshot(request).await.unwrap();
        let status = response.status().as_u16();
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        (
            status,
            serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        )
    }

    #[tokio::test]
    async fn only_an_admin_reads_and_changes_the_settings_and_a_change_is_audited() {
        let (_db, state) = app().await;
        let admin = store::create_or_get_user(&state.pool, "eva@club.example", None)
            .await
            .unwrap();
        store::set_admin(&state.pool, admin).await.unwrap();
        let change = json!({ "enabled": true });
        let member = "ann@club.example";
        let refused = (
            api(&state, member, "GET", Value::Null).await.0,
            api(&state, member, "PATCH", change.clone()).await.0,
        );
        let changed = api(&state, "eva@club.example", "PATCH", change).await.0;
        let read = api(&state, "eva@club.example", "GET", Value::Null).await.1;
        let filter = audit::Filter {
            user: None,
            action: Some("mcp.settings.updated".to_string()),
            before: None,
            limit: 10,
        };
        let audited = audit::list(&state.pool, &filter).await.unwrap().len();
        assert_eq!(
            (refused, changed, read, audited),
            (
                (403, 403),
                204,
                json!({
                    "enabled": true,
                    "anonymous": false,
                    "server_name": null,
                    "instructions": null,
                    "requests_per_minute": 60,
                    "default_name": "Example Club",
                    "default_instructions": mcp_settings::default_instructions("Example Club"),
                    "address": "https://club.example/mcp",
                }),
                1
            )
        );
    }

    async fn make_admin(state: &AppState, email: &str) {
        let admin = store::create_or_get_user(&state.pool, email, None)
            .await
            .unwrap();
        store::set_admin(&state.pool, admin).await.unwrap();
    }

    async fn audited_changes(state: &AppState) -> Vec<Value> {
        let filter = audit::Filter {
            user: None,
            action: Some("mcp.settings.updated".to_string()),
            before: None,
            limit: 10,
        };
        let entries = audit::list(&state.pool, &filter).await.unwrap();
        entries.into_iter().map(|entry| entry.details).collect()
    }

    #[tokio::test]
    async fn the_rate_limit_is_60_until_an_admin_changes_it_which_is_audited() {
        let (_db, state) = app().await;
        make_admin(&state, "eva@club.example").await;
        let read = || api(&state, "eva@club.example", "GET", Value::Null);
        let before = read().await.1["requests_per_minute"].clone();
        let change = json!({ "requests_per_minute": 120 });
        let changed = api(&state, "eva@club.example", "PATCH", change.clone())
            .await
            .0;
        let after = read().await.1["requests_per_minute"].clone();
        assert_eq!(
            (before, changed, after, audited_changes(&state).await),
            (json!(60), 204, json!(120), vec![change])
        );
    }

    #[tokio::test]
    async fn a_rate_limit_outside_10_to_600_is_refused_and_nothing_is_stored() {
        let (_db, state) = app().await;
        make_admin(&state, "eva@club.example").await;
        let mut refused = Vec::new();
        for limit in [-1, 0, 9, 601] {
            let change = json!({ "enabled": true, "requests_per_minute": limit });
            refused.push(api(&state, "eva@club.example", "PATCH", change).await);
        }
        let stored = api(&state, "eva@club.example", "GET", Value::Null).await.1;
        let audited = audited_changes(&state).await.len();
        let mut accepted = Vec::new();
        for limit in [10, 600] {
            let change = json!({ "requests_per_minute": limit });
            accepted.push(api(&state, "eva@club.example", "PATCH", change).await.0);
        }
        let refusal = json!({ "reason": "invalid_requests_per_minute" });
        assert_eq!(
            (
                refused,
                &stored["enabled"],
                &stored["requests_per_minute"],
                audited,
                accepted
            ),
            (
                vec![(400, refusal); 4],
                &json!(false),
                &json!(60),
                0,
                vec![204, 204]
            )
        );
    }

    #[tokio::test]
    async fn more_than_60_requests_a_minute_from_one_address_are_refused() {
        let (_db, state) = app_with_mcp(true).await;
        let app = router(state);
        let list = || request("tools/list", json!({}));
        let mut first_60 = Vec::new();
        for _ in 0..60 {
            first_60.push(send(&app, "203.0.113.7", &[], list()).await.0);
        }
        let next = send(&app, "203.0.113.7", &[], list()).await.0;
        let another = send(&app, "203.0.113.8", &[], list()).await.0;
        assert_eq!((first_60, next, another), (vec![200; 60], 429, 200));
    }

    #[tokio::test]
    async fn a_lowered_rate_limit_holds_for_the_window_that_has_begun() {
        let (_db, state) = app_with_mcp(true).await;
        let app = router(state.clone());
        let list = || request("tools/list", json!({}));
        let mut before = Vec::new();
        for _ in 0..9 {
            before.push(send(&app, "203.0.113.7", &[], list()).await.0);
        }
        let change = McpSettingsChange {
            requests_per_minute: Some(10),
            ..Default::default()
        };
        set(&state, change).await;
        let tenth = send(&app, "203.0.113.7", &[], list()).await.0;
        let eleventh = send(&app, "203.0.113.7", &[], list()).await.0;
        assert_eq!((before, tenth, eleventh), (vec![200; 9], 200, 429));
    }

    #[tokio::test]
    async fn a_request_from_another_origin_is_refused() {
        let (_db, state) = app_with_mcp(true).await;
        let list = || request("tools/list", json!({}));
        let foreign = [("origin", "https://evil.example")];
        let own = [("origin", "https://club.example")];
        assert_eq!(
            (
                post(&state, &foreign, list()).await.0,
                post(&state, &own, list()).await.0,
                post(&state, &[], list()).await.0,
            ),
            (403, 200, 200)
        );
    }

    /// What is logged while it lives, as JSON lines.
    #[derive(Clone, Default)]
    struct Logs(Arc<Mutex<Vec<u8>>>);

    impl Write for Logs {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(bytes);
            Ok(bytes.len())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    impl Logs {
        fn capture(&self) -> tracing::subscriber::DefaultGuard {
            // With one subscriber only, a test on another thread that
            // reaches a log line first turns it off for every thread
            static SECOND: OnceLock<tracing::Dispatch> = OnceLock::new();
            SECOND.get_or_init(|| {
                let subscriber = tracing_subscriber::fmt().with_writer(std::io::sink);
                tracing::Dispatch::new(subscriber.finish())
            });
            let logs = self.clone();
            let subscriber = tracing_subscriber::fmt()
                .json()
                .with_writer(move || logs.clone())
                .finish();
            tracing::subscriber::set_default(subscriber)
        }

        /// The fields of every line about an MCP call.
        fn calls(&self) -> Vec<Value> {
            String::from_utf8(self.0.lock().unwrap().clone())
                .unwrap()
                .lines()
                .map(|line| serde_json::from_str::<Value>(line).unwrap()["fields"].clone())
                .filter(|fields| fields["entry"] == "mcp")
                .collect()
        }
    }

    async fn audit_entries(state: &AppState) -> usize {
        let filter = audit::Filter {
            user: None,
            action: None,
            before: None,
            limit: 100,
        };
        audit::list(&state.pool, &filter).await.unwrap().len()
    }

    #[tokio::test]
    async fn every_call_writes_one_log_line_and_nothing_to_the_audit_log() {
        let (_db, state) = app_with_mcp(true).await;
        let audited = audit_entries(&state).await;
        let logs = Logs::default();
        let guard = logs.capture();
        let arguments = json!({ "text": "a".repeat(500) });
        let named = json!({ "name": "search_notes", "arguments": arguments,
            "_meta": { "io.modelcontextprotocol/clientInfo":
                { "name": "club-client", "version": "1" } } });
        post(&state, &[], request("tools/call", named)).await;
        let headers = [("user-agent", "other-client/2")];
        let unknown = json!({ "name": "add_note", "arguments": {} });
        post(&state, &headers, request("tools/call", unknown)).await;
        drop(guard);
        let result = json!({ "args": arguments, "anonymous": true }).to_string();
        let short = format!("{}…", &arguments.to_string()[..200]);
        assert_eq!(
            (logs.calls(), audit_entries(&state).await),
            (
                vec![
                    json!({ "message": "MCP call", "entry": "mcp", "tool": "search_notes",
                        "arguments": short, "result_size": result.len(),
                        "client": "club-client", "actor": "anonymous",
                        "address": "203.0.113.7" }),
                    json!({ "message": "MCP call", "entry": "mcp", "tool": "add_note",
                        "arguments": "{}", "result_size": 0,
                        "client": "other-client/2", "actor": "anonymous",
                        "address": "203.0.113.7" }),
                ],
                audited
            )
        );
    }

    #[tokio::test]
    async fn a_long_result_comes_in_parts_until_it_is_complete() {
        let (_db, state) = app_with_mcp(true).await;
        let text = "å".repeat(35_000);
        let mut whole = String::new();
        let mut parts = 0;
        let mut marker = None;
        while parts == 0 || (marker.is_some() && parts < 10) {
            let mut arguments = json!({ "text": text });
            if let Some(marker) = marker {
                arguments["next_part"] = marker;
            }
            let called = call_over_mcp(&state, "search_notes", arguments).await;
            let result = &called["result"];
            whole.push_str(result["content"][0]["text"].as_str().unwrap());
            parts += 1;
            marker = result["_meta"].get("next_part").cloned();
            // The LLM reads the marker in the result itself
            if let Some(marker) = &marker {
                let note = result["content"][1]["text"].as_str().unwrap();
                assert!(note.contains(&format!("`next_part` set to {marker}")));
            }
        }
        let no_such = json!({ "next_part": "far" });
        let refused = call_over_mcp(&state, "search_notes", no_such).await;
        let listed = post(&state, &[], request("tools/list", json!({}))).await.1;
        let schema = &listed["result"]["tools"][0]["inputSchema"];
        assert_eq!(
            (
                whole,
                parts,
                &refused["error"]["message"],
                &schema["properties"]["next_part"]["type"],
            ),
            (
                json!({ "args": { "text": text }, "anonymous": true }).to_string(),
                3,
                &json!("there is no such part of the result"),
                &json!("string"),
            )
        );
    }
}
