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
use std::pin::Pin;
use std::sync::Arc;

use skali_module_api::{Authorize, Ctx, Refused, Scope};

use super::{ApiError, AppState};
use crate::auth::access::ScopeRef;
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
    let checks = Checks {
        state,
        principal,
        module,
    };
    if let Err(error) = checks.action(&permission, None).await {
        return error.into_response();
    }
    let ctx = Ctx::new(
        checks.principal.actor(),
        checks.state.pool.clone(),
        Arc::new(checks),
    );
    parts.extensions.insert(ctx);
    next.run(Request::from_parts(parts, body)).await
}

/// The permission check a module's handler reaches through its context:
/// the same one the guard runs, for the same principal.
struct Checks {
    state: AppState,
    principal: Principal,
    module: String,
}

impl Checks {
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
