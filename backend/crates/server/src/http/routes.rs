//! Route registration. A route can only be added together with the rule
//! that says who may call it, so none is left without one.

use axum::extract::{FromRequestParts, Request, State};
use axum::handler::Handler;
use axum::http::Method;
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, patch, post, put};
use axum::Router;

use std::future::Future;
use std::net::{IpAddr, SocketAddr};
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use axum::extract::ConnectInfo;
use skali_module_api::{
    Actor, AddressRead, Audit, AuditError, Authorize, Ctx, Directory, DisplayNames, Language,
    ListedUser, Refused, Scope, Timezone, UserId, UsersError,
};

use super::{ApiError, AppState};
use crate::auth::access::ScopeRef;
use crate::auth::admin::{self, RegisterError};
use crate::auth::audit;
use crate::auth::extractor::{authorize, authorize_action};
use crate::auth::panel::{Panel, PanelNote, TileState};
use crate::auth::{store, Principal};
use crate::language;
use crate::settings;

/// Who may call a route.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RouteRule {
    Public,
    LoggedIn,
    Admin,
}

/// A registered route and its rule, kept for `describe` and the contract
/// test.
#[derive(Debug, Clone)]
pub struct Declared {
    pub method: Method,
    pub path: &'static str,
    pub rule: RouteRule,
}

pub struct Routes {
    /// None when the routes are only listed: then none is served.
    state: Option<AppState>,
    router: Router<AppState>,
    declared: Vec<Declared>,
}

impl Routes {
    pub fn new(state: AppState) -> Self {
        Routes {
            state: Some(state),
            ..Routes::listing()
        }
    }

    /// Routes that are declared but never served, so they need no state.
    pub fn listing() -> Self {
        Routes {
            state: None,
            router: Router::new(),
            declared: Vec::new(),
        }
    }

    pub fn get<H, T>(self, path: &'static str, handler: H, rule: RouteRule) -> Self
    where
        H: Handler<T, AppState>,
        T: 'static,
    {
        self.add(Method::GET, path, get(handler), rule)
    }

    pub fn post<H, T>(self, path: &'static str, handler: H, rule: RouteRule) -> Self
    where
        H: Handler<T, AppState>,
        T: 'static,
    {
        self.add(Method::POST, path, post(handler), rule)
    }

    pub fn delete<H, T>(self, path: &'static str, handler: H, rule: RouteRule) -> Self
    where
        H: Handler<T, AppState>,
        T: 'static,
    {
        self.add(Method::DELETE, path, delete(handler), rule)
    }

    pub fn patch<H, T>(self, path: &'static str, handler: H, rule: RouteRule) -> Self
    where
        H: Handler<T, AppState>,
        T: 'static,
    {
        self.add(Method::PATCH, path, patch(handler), rule)
    }

    pub fn put<H, T>(self, path: &'static str, handler: H, rule: RouteRule) -> Self
    where
        H: Handler<T, AppState>,
        T: 'static,
    {
        self.add(Method::PUT, path, put(handler), rule)
    }

    fn add(
        mut self,
        method: Method,
        path: &'static str,
        handler: axum::routing::MethodRouter<AppState>,
        rule: RouteRule,
    ) -> Self {
        if let Some(state) = &self.state {
            let guard = middleware::from_fn_with_state((state.clone(), rule), guard);
            self.router = self.router.route(path, handler.route_layer(guard));
        }
        self.declared.push(Declared { method, path, rule });
        self
    }

    /// Adds a route of the module `module` at `/api/modules/<id><path>`,
    /// behind the check of its `permission` (the action's short name).
    pub fn module(
        mut self,
        module: &str,
        path: &str,
        handler: axum::routing::MethodRouter,
        permission: &str,
    ) -> Self {
        let Some(state) = self.state.clone() else {
            return self;
        };
        let guarded = Guarded {
            state,
            module: module.to_string(),
            permission: permission.to_string(),
        };
        let guard = middleware::from_fn_with_state(guarded, action_guard);
        self.router = self.router.route(
            &format!("/api/modules/{module}{path}"),
            handler.route_layer(guard).with_state(()),
        );
        self
    }

    pub fn declared(&self) -> &[Declared] {
        &self.declared
    }

    pub fn into_router(self) -> Router<AppState> {
        self.router
    }
}

/// The settings every context has, as they are when it is made; on failure
/// the name of the one that could not be read.
async fn context_settings(
    state: &AppState,
) -> Result<(Timezone, Language), (&'static str, sqlx::Error)> {
    let zone = settings::timezone(&state.pool)
        .await
        .map_err(|error| ("timezone", error))?;
    let language = language::in_force(&state.pool, &state.layout)
        .await
        .map_err(|error| ("language", error))?;
    Ok((Timezone::new(zone), Language::new(language.code())))
}

/// Lets a request through only when its principal may use the route.
async fn guard(
    State((state, rule)): State<(AppState, RouteRule)>,
    request: Request,
    next: Next,
) -> Response {
    let (mut parts, body) = request.into_parts();
    let principal = match Principal::from_request_parts(&mut parts, &state).await {
        Ok(principal) => principal,
        Err(never) => match never {},
    };
    match authorize(&principal, rule) {
        Ok(()) => next.run(Request::from_parts(parts, body)).await,
        Err(error) => error.into_response(),
    }
}

/// What the guard of a module's route knows.
#[derive(Clone)]
struct Guarded {
    state: AppState,
    module: String,
    permission: String,
}

/// Why a module got no context.
#[derive(Debug)]
pub(crate) enum NoContext {
    /// The principal may not do the action.
    Refused(ApiError),
    /// A setting that every context has could not be read: its name, and why.
    Unread(&'static str, sqlx::Error),
}

/// The context a module works in for `principal`, once it may do the
/// module's action `permission`: the one check of routes and commands.
pub(crate) async fn context(
    state: AppState,
    principal: Principal,
    module: String,
    permission: &str,
    ip: Option<IpAddr>,
) -> Result<Ctx, NoContext> {
    let checks = permitted(state, principal, module, permission, ip)
        .await
        .map_err(NoContext::Refused)?;
    finish(checks).await
}

async fn finish(checks: Checks) -> Result<Ctx, NoContext> {
    let (zone, language) = context_settings(&checks.state)
        .await
        .map_err(|(setting, error)| NoContext::Unread(setting, error))?;
    Ok(checks.into_ctx(zone, language))
}

/// Whether `principal` may do the module's action `permission`: the check of
/// [`context`], without making one.
pub(crate) async fn may(
    state: AppState,
    principal: Principal,
    module: String,
    permission: &str,
) -> bool {
    permitted(state, principal, module, permission, None)
        .await
        .is_ok()
}

async fn permitted(
    state: AppState,
    principal: Principal,
    module: String,
    permission: &str,
    ip: Option<IpAddr>,
) -> Result<Checks, ApiError> {
    let checks = Checks {
        state,
        acting: Acting::For(principal),
        module,
        ip,
        tool: false,
    };
    checks.action(permission, None).await?;
    Ok(checks)
}

/// The context of an MCP tool call: that of [`context`], with a sender that
/// refuses every mail, so that an LLM cannot cause one to be sent, and with
/// no list of users.
pub(crate) async fn tool_context(
    state: AppState,
    principal: Principal,
    module: String,
    permission: &str,
    ip: Option<IpAddr>,
) -> Result<Ctx, NoContext> {
    let state = AppState {
        mailer: crate::mail::refused_to_tools(),
        mail: Default::default(),
        ..state
    };
    let checks = permitted(state, principal, module, permission, ip)
        .await
        .map_err(NoContext::Refused)?;
    finish(Checks {
        tool: true,
        ..checks
    })
    .await
}

/// The context of a module's tick, whose actor is the system. Only
/// `skali tick` and the test support for it call this.
pub(crate) async fn system_context(state: AppState, module: String) -> Result<Ctx, sqlx::Error> {
    let (zone, language) = context_settings(&state).await.map_err(|(_, error)| error)?;
    Ok(Checks {
        state,
        acting: Acting::System,
        module,
        ip: None,
        tool: false,
    }
    .into_ctx(zone, language))
}

/// How long a tile's hook gets to give its note.
const NOTE_LIMIT: Duration = Duration::from_millis(200);
/// The most characters a note has on its card.
const NOTE_MOST: usize = 60;

/// Puts the note of each tile on the panel that `principal` may use
/// (ADR 0034 §1). The hooks run at the same time; one that is slow or fails
/// leaves its card without a note.
pub(crate) async fn add_notes(state: &AppState, principal: &Principal, panel: &mut Panel) {
    let usable = panel
        .sections
        .iter_mut()
        .flat_map(|section| &mut section.tiles)
        .filter(|tile| tile.enabled && tile.state == TileState::Available);
    let hooked: Vec<_> = usable
        .filter_map(|tile| {
            let module = state.modules.iter().find(|m| m.id == tile.module)?;
            let hook = module.notes.iter().find(|hook| hook.tile() == tile.id)?;
            Some((tile, hook.clone()))
        })
        .collect();
    if hooked.is_empty() {
        return;
    }
    let (zone, language) = match context_settings(state).await {
        Ok(settings) => settings,
        Err((setting, error)) => {
            tracing::warn!(%error, "no notes on the panel: could not read the {setting}");
            return;
        }
    };
    let deadline = tokio::time::Instant::now() + NOTE_LIMIT;
    let reading: Vec<_> = hooked
        .into_iter()
        .map(|(tile, hook)| {
            let checks = Checks {
                state: state.clone(),
                acting: Acting::For(principal.clone()),
                module: tile.module.clone(),
                ip: None,
                tool: false,
            };
            let ctx = checks.into_ctx(zone.clone(), language);
            // A task of its own, so that a panic ends the hook and no more
            (tile, tokio::spawn(async move { hook.read(ctx).await }))
        })
        .collect();
    for (tile, mut read) in reading {
        let why = match tokio::time::timeout_at(deadline, &mut read).await {
            Ok(Ok(note)) => {
                tile.note = note.map(|note| PanelNote {
                    text: cut(note.text),
                    tone: note.tone,
                });
                continue;
            }
            Ok(Err(_)) => "it failed",
            Err(_) => {
                read.abort();
                "it took too long"
            }
        };
        // Never the note's text, which may name people
        let (module, tile) = (&tile.module, &tile.id);
        tracing::warn!(module, tile, why, "a tile has no note on its card");
    }
}

fn cut(text: String) -> String {
    if text.chars().count() <= NOTE_MOST {
        return text;
    }
    let kept: String = text.chars().take(NOTE_MOST - 1).collect();
    format!("{kept}\u{2026}")
}

/// Lets a request through only when its principal may do the action the
/// module's route names, and hands the handler its context.
async fn action_guard(State(guarded): State<Guarded>, request: Request, next: Next) -> Response {
    let Guarded {
        state,
        module,
        permission,
    } = guarded;
    let (mut parts, body) = request.into_parts();
    let principal = match Principal::from_request_parts(&mut parts, &state).await {
        Ok(principal) => principal,
        Err(never) => match never {},
    };
    // A request made in a test has no peer, and so no address
    let ip = parts
        .extensions
        .get::<ConnectInfo<SocketAddr>>()
        .map(|peer| state.config.client_ip(&parts.headers, peer.0));
    match context(state, principal, module, &permission, ip).await {
        Ok(ctx) => parts.extensions.insert(ctx),
        Err(NoContext::Refused(error)) => return error.into_response(),
        Err(NoContext::Unread(setting, error)) => {
            tracing::error!(%error, "could not read the {setting}");
            return ApiError::internal().into_response();
        }
    };
    next.run(Request::from_parts(parts, body)).await
}

/// What a module's handler reaches through its context: the permission
/// check, the same one the guard runs, for the same principal; and the
/// audit log, with the same actor; and the display names of users.
struct Checks {
    state: AppState,
    acting: Acting,
    module: String,
    ip: Option<IpAddr>,
    /// Whether it is an MCP tool that is called.
    tool: bool,
}

/// Whom a context works for. The system is not a [`Principal`]: that is who
/// makes a request or runs a command, and neither can be the system.
enum Acting {
    For(Principal),
    System,
}

impl Checks {
    fn into_ctx(self, timezone: Timezone, language: Language) -> Ctx {
        let modules = &self.state.modules;
        let needs = modules
            .iter()
            .find(|module| module.id == self.module)
            .map(|module| module.needs.clone())
            .unwrap_or_default();
        let offers: Vec<_> = modules
            .iter()
            .flat_map(|module| module.offers.clone())
            .collect();
        let checks = Arc::new(self);
        let public_url = checks.state.config.public_url.clone();
        Ctx::new(
            match &checks.acting {
                Acting::For(principal) => principal.actor(),
                Acting::System => Actor::System,
            },
            checks.state.pool.clone(),
            checks.clone(),
            checks.clone(),
            checks.clone(),
            crate::mail::logged(checks.state.mailer.clone(), &checks.module),
            timezone,
            language,
            public_url,
        )
        .asking(&needs, offers)
    }

    async fn action(&self, action: &str, scope: Option<&Scope>) -> Result<(), ApiError> {
        let scope = scope.map(|scope| ScopeRef {
            scope_type: scope.scope_type.clone(),
            scope_id: scope.scope_id.clone(),
        });
        let name = format!("{}.{action}", self.module);
        match &self.acting {
            Acting::For(principal) => {
                authorize_action(&self.state, principal, &name, scope.as_ref()).await
            }
            // Every action this module declares, on any scope and with its
            // tile on or off, and nothing else
            Acting::System => self
                .state
                .modules
                .iter()
                .find(|module| module.id == self.module)
                .and_then(|module| module.rule_for(&name))
                .map(|_| ())
                .ok_or_else(ApiError::forbidden),
        }
    }
}

impl Authorize for Checks {
    fn authorize<'a>(
        &'a self,
        action: &'a str,
        scope: Option<&'a Scope>,
    ) -> Pin<Box<dyn Future<Output = Result<(), Refused>> + Send + 'a>> {
        Box::pin(async move {
            self.action(action, scope)
                .await
                .map_err(|error| error.refused())
        })
    }
}

impl Directory for Checks {
    fn display_names<'a>(
        &'a self,
        ids: &'a [UserId],
        language: Language,
    ) -> Pin<Box<dyn Future<Output = Result<DisplayNames, sqlx::Error>> + Send + 'a>> {
        Box::pin(store::display_names(&self.state.pool, ids, language))
    }

    fn list_users<'a>(
        &'a self,
        like: Option<&'a str>,
    ) -> Pin<Box<dyn Future<Output = Result<Vec<ListedUser>, UsersError>> + Send + 'a>> {
        Box::pin(async move {
            if self.tool {
                return Err(UsersError::NotAvailableToTools);
            }
            store::listed_users(&self.state.pool, like)
                .await
                .map_err(|error| {
                    tracing::error!(%error, module = %self.module, "could not list the users");
                    UsersError::Failed
                })
        })
    }

    fn users_holding<'a>(
        &'a self,
        tile: &'a str,
    ) -> Pin<Box<dyn Future<Output = Result<Vec<ListedUser>, UsersError>> + Send + 'a>> {
        Box::pin(async move {
            if self.tool {
                return Err(UsersError::NotAvailableToTools);
            }
            let own = self
                .state
                .modules
                .iter()
                .filter(|module| module.id == self.module)
                .flat_map(|module| &module.tiles)
                .any(|own| own.id == tile);
            if !own {
                return Err(UsersError::NotOwnTile);
            }
            store::users_holding(&self.state.pool, tile)
                .await
                .map_err(|error| {
                    tracing::error!(%error, module = %self.module, "could not list who holds a tile");
                    UsersError::Failed
                })
        })
    }

    fn register_user<'a>(
        &'a self,
        name: &'a str,
    ) -> Pin<Box<dyn Future<Output = Result<UserId, UsersError>> + Send + 'a>> {
        Box::pin(async move {
            if self.tool {
                return Err(UsersError::NotAvailableToTools);
            }
            let admin = match &self.acting {
                Acting::For(Principal::User(user)) if user.is_admin => user.id,
                _ => return Err(UsersError::NotAdmin),
            };
            match admin::register(&self.state.pool, admin, name, self.ip).await {
                Ok(user) => Ok(user.id),
                Err(RegisterError::NameRequired) => Err(UsersError::NameRequired),
                Err(RegisterError::Database(error)) => {
                    tracing::error!(%error, module = %self.module, "could not register a user");
                    Err(UsersError::Failed)
                }
            }
        })
    }

    fn user_addresses<'a>(&'a self, ids: &'a [UserId]) -> AddressRead<'a> {
        Box::pin(store::user_addresses(&self.state.pool, ids))
    }

    fn admin_addresses(
        &self,
    ) -> Pin<Box<dyn Future<Output = Result<Vec<String>, sqlx::Error>> + Send + '_>> {
        Box::pin(store::admin_addresses(&self.state.pool))
    }
}

impl Audit for Checks {
    fn record<'a>(
        &'a self,
        action: &'a str,
        target: Option<(&'a str, &'a str)>,
        details: serde_json::Value,
    ) -> Pin<Box<dyn Future<Output = Result<(), AuditError>> + Send + 'a>> {
        Box::pin(async move {
            // A module cannot write what looks like another's entry
            let own = action
                .strip_prefix(&self.module)
                .and_then(|rest| rest.strip_prefix('.'))
                .is_some_and(|rest| !rest.is_empty());
            if !own {
                return Err(AuditError::ForeignAction);
            }
            let actor = match &self.acting {
                Acting::For(Principal::User(user)) => audit::Actor::User(user.id),
                Acting::For(Principal::Anonymous) => audit::Actor::Anonymous,
                Acting::System => audit::Actor::System,
            };
            audit::write(&self.state.pool, actor, action, target, details, self.ip)
                .await
                .map_err(|error| {
                    tracing::error!(%error, action, "could not write the audit log");
                    AuditError::NotWritten
                })
        })
    }
}
