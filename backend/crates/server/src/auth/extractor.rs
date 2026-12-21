//! Reads the session cookie of a request into a [`Principal`].

use axum::extract::FromRequestParts;
use axum::http::request::Parts;
use axum::http::{header, HeaderMap};
use chrono::Utc;

use super::access::{decide, Decision};
use super::{sessions, store, Principal};
use crate::http::{ApiError, AppState, RouteRule};

/// Whether `principal` may call a route with `rule`.
pub fn authorize(principal: &Principal, rule: RouteRule) -> Result<(), ApiError> {
    match (rule, principal) {
        (RouteRule::Public, _) | (RouteRule::LoggedIn, Principal::User(_)) => Ok(()),
        (RouteRule::LoggedIn, Principal::Anonymous) => Err(ApiError::login_required()),
        (RouteRule::Admin, principal) => match decide(principal) {
            Decision::Allow => Ok(()),
            Decision::LoginRequired => Err(ApiError::login_required()),
            Decision::Forbidden => Err(ApiError::forbidden()),
        },
    }
}

impl FromRequestParts<AppState> for Principal {
    type Rejection = std::convert::Infallible;

    /// A missing or invalid cookie makes the visitor anonymous.
    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        Ok(principal_of(parts, state)
            .await
            .unwrap_or(Principal::Anonymous))
    }
}

/// The session id a request carries in its cookies, if any.
pub fn session_cookie(headers: &HeaderMap) -> Option<&str> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(';'))
        .filter_map(|pair| pair.trim().split_once('='))
        .find(|(name, _)| *name == sessions::COOKIE)
        .map(|(_, value)| value)
}

async fn principal_of(parts: &Parts, state: &AppState) -> Option<Principal> {
    let cookie = session_cookie(&parts.headers)?;
    let user = sessions::resolve(&state.pool, cookie, Utc::now())
        .await
        .ok()??;
    store::load_principal(&state.pool, user)
        .await
        .ok()?
        .map(Principal::User)
}
