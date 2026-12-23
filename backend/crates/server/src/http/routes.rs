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

use axum::extract::ConnectInfo;
use skali_module_api::{Audit, AuditError, Authorize, Ctx, Refused, Scope};

use super::{ApiError, AppState};
use crate::auth::access::ScopeRef;
use crate::auth::audit;
use crate::auth::extractor::{authorize, authorize_action};
use crate::auth::Principal;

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

/// The context a module works in for `principal`, once it may do the
/// module's action `permission`: the one check of routes and commands.
pub(crate) async fn context(
    state: AppState,
    principal: Principal,
    module: String,
    permission: &str,
    ip: Option<IpAddr>,
) -> Result<Ctx, ApiError> {
    let checks = Checks {
        state,
        principal,
        module,
        ip,
    };
    checks.action(permission, None).await?;
    Ok(checks.into_ctx())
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
        Err(error) => return error.into_response(),
    };
    next.run(Request::from_parts(parts, body)).await
}

/// What a module's handler reaches through its context: the permission
/// check, the same one the guard runs, for the same principal; and the
/// audit log, where that principal is the actor.
struct Checks {
    state: AppState,
    principal: Principal,
    module: String,
    ip: Option<IpAddr>,
}

impl Checks {
    fn into_ctx(self) -> Ctx {
        let checks = Arc::new(self);
        Ctx::new(
            checks.principal.actor(),
            checks.state.pool.clone(),
            checks.clone(),
            checks,
        )
    }

    async fn action(&self, action: &str, scope: Option<&Scope>) -> Result<(), ApiError> {
        let scope = scope.map(|scope| ScopeRef {
            scope_type: scope.scope_type.clone(),
            scope_id: scope.scope_id.clone(),
        });
        authorize_action(
            &self.state,
            &self.principal,
            &format!("{}.{action}", self.module),
            scope.as_ref(),
        )
        .await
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
            let actor = match &self.principal {
                Principal::User(user) => audit::Actor::User(user.id),
                Principal::Anonymous => audit::Actor::Anonymous,
            };
            audit::record(&self.state.pool, actor, action, target, details, self.ip)
                .await
                .map_err(|error| {
                    tracing::error!(%error, action, "could not write the audit log");
                    AuditError::NotWritten
                })
        })
    }
}
