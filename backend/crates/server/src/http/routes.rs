//! Route registration. A route can only be added together with the rule
//! that says who may call it, so none is left without one.

use axum::extract::{FromRequestParts, Request, State};
use axum::handler::Handler;
use axum::http::Method;
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, patch, post, put};
use axum::Router;

use super::AppState;
use crate::auth::extractor::authorize;
use crate::auth::Principal;

/// Who may call a route.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RouteRule {
    Public,
    LoggedIn,
    Admin,
}

/// A registered route and its rule, kept for the contract test.
#[cfg_attr(not(test), allow(dead_code))]
#[derive(Debug, Clone)]
pub struct Declared {
    pub method: Method,
    pub path: &'static str,
    pub rule: RouteRule,
}

pub struct Routes {
    state: AppState,
    router: Router<AppState>,
    declared: Vec<Declared>,
}

impl Routes {
    pub fn new(state: AppState) -> Self {
        Routes {
            state,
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
        let guard = middleware::from_fn_with_state((self.state.clone(), rule), guard);
        self.router = self.router.route(path, handler.route_layer(guard));
        self.declared.push(Declared { method, path, rule });
        self
    }

    #[cfg_attr(not(test), allow(dead_code))]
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
