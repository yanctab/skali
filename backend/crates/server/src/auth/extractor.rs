//! Reads the session cookie of a request into a [`Principal`].

use axum::extract::FromRequestParts;
use axum::http::request::Parts;
use axum::http::{header, HeaderMap};
use chrono::Utc;

use super::access::{decide, decide_action, Decision, ScopeRef};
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

/// Whether `principal` may do the action named `full_permission_name`
/// (such as `board.post`), on `scope` when the rule is scoped. The tile
/// of the action's module must be granted to the principal and turned
/// on; a tile that is turned off does not exist for non-admins. A
/// failing database refuses the action.
#[allow(dead_code)] // tile routes will call it; none exist yet
pub async fn authorize_action(
    state: &AppState,
    principal: &Principal,
    full_permission_name: &str,
    scope: Option<&ScopeRef>,
) -> Result<(), ApiError> {
    let (module, rule) = state
        .modules
        .iter()
        .find_map(|module| Some((module, module.rule_for(full_permission_name)?)))
        .ok_or_else(ApiError::forbidden)?;
    let settings = store::load_tile_settings(&state.pool)
        .await
        .map_err(|_| ApiError::forbidden())?;
    if matches!(principal, Principal::User(user) if user.is_admin) {
        return Ok(());
    }
    let mut decision = Decision::Forbidden;
    let mut any_on = module.tiles.is_empty();
    for tile in &module.tiles {
        let setting = settings.get(&tile.id);
        if !setting.is_none_or(|setting| setting.enabled) {
            continue;
        }
        any_on = true;
        let tile_rule = tile
            .available_with
            .as_deref()
            .and_then(|name| module.rule_for(name));
        let grants = setting.map_or(&[][..], |setting| setting.grants.as_slice());
        match decide_action(principal, rule, tile_rule, grants, scope) {
            Decision::Allow => {
                decision = Decision::Allow;
                break;
            }
            Decision::LoginRequired => decision = Decision::LoginRequired,
            Decision::Forbidden => {}
        }
    }
    if !any_on {
        return Err(ApiError::not_found());
    }
    match decision {
        Decision::Allow => Ok(()),
        Decision::LoginRequired => Err(ApiError::login_required()),
        Decision::Forbidden => Err(ApiError::forbidden()),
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::access::Grant;
    use crate::auth::UserPrincipal;
    use crate::config::{Config, Environment};
    use crate::testdb::TestDb;
    use skali_module_api::{Module, Permission, Rule, Tile};
    use std::sync::Arc;

    async fn state(db: &TestDb) -> AppState {
        crate::database::migrate_command(Some(&db.url()), &[])
            .await
            .unwrap();
        let pool = crate::database::pool(Some(&db.url())).await.unwrap();
        let modules = vec![Module::new("board")
            .tile(Tile::new("board").available_with("board.use"))
            .permissions([
                Permission::new("use", Rule::Public),
                Permission::new("post", Rule::LoggedIn),
            ])];
        store::record_tiles_seen(&pool, &modules).await.unwrap();
        AppState {
            modules: Arc::new(modules),
            pool,
            config: Config {
                public_url: "http://localhost:8080".to_string(),
                environment: Environment::Development,
                client_ip_header: None,
            },
        }
    }

    fn bob(is_admin: bool) -> Principal {
        Principal::User(UserPrincipal {
            id: 1,
            email: "bob@club.example".to_string(),
            display_name: "bob".to_string(),
            is_admin,
            groups: Vec::new(),
            scoped_roles: Vec::new(),
        })
    }

    #[tokio::test]
    async fn an_action_answers_401_for_anonymous_and_403_when_not_permitted() {
        let db = TestDb::new().await;
        let state = state(&db).await;
        // Not granted: anonymous must log in, a logged-in user is refused.
        assert_eq!(
            authorize_action(&state, &Principal::Anonymous, "board.post", None).await,
            Err(ApiError::login_required())
        );
        assert_eq!(
            authorize_action(&state, &bob(false), "board.post", None).await,
            Err(ApiError::forbidden())
        );
        store::add_grant(&state.pool, "board", &Grant::LoggedIn)
            .await
            .unwrap();
        assert_eq!(
            authorize_action(&state, &bob(false), "board.post", None).await,
            Ok(())
        );
    }

    #[tokio::test]
    async fn a_turned_off_tile_answers_404_for_non_admins_only() {
        let db = TestDb::new().await;
        let state = state(&db).await;
        store::add_grant(&state.pool, "board", &Grant::LoggedIn)
            .await
            .unwrap();
        store::change_tile(&state.pool, "board", store::TileChange::Enabled(false))
            .await
            .unwrap();
        assert_eq!(
            authorize_action(&state, &bob(false), "board.post", None).await,
            Err(ApiError::not_found())
        );
        assert_eq!(
            authorize_action(&state, &bob(true), "board.post", None).await,
            Ok(())
        );
    }
}
