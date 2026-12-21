//! The HTTP API. For now: a health check and the panel.
//!
//! There is no login yet, so every visitor is anonymous: a tile is
//! `available` when its permission is public and `login_required`
//! otherwise. Hidden tiles are left out for visitors who may not use them.

use std::sync::Arc;

use axum::extract::State;
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use sqlx::PgPool;

use crate::auth::links::{self, Purpose};
use crate::auth::{hashing, sessions, store, Principal};
use crate::config::Config;
use skali_module_api::{Module, Rule, Visibility};

#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TileState {
    Available,
    LoginRequired,
}

#[derive(Debug, Serialize)]
pub struct PanelTile {
    pub id: String,
    pub module: String,
    pub title: String,
    pub description: String,
    pub icon: String,
    pub route: Option<String>,
    pub state: TileState,
}

#[derive(Debug, Serialize)]
pub struct Panel {
    pub tiles: Vec<PanelTile>,
}

/// What every request handler can reach.
#[derive(Clone)]
pub struct AppState {
    pub modules: Arc<Vec<Module>>,
    pub pool: PgPool,
    pub config: Config,
}

pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/api/healthz", get(healthz))
        .route("/api/panel", get(panel))
        .route("/api/me", get(me))
        .route("/api/auth/login", post(login))
        .route("/api/auth/links/redeem", post(redeem_link))
        .with_state(state)
}

async fn me(principal: Principal) -> Response {
    match principal {
        Principal::User(user) => Json(user).into_response(),
        Principal::Anonymous => StatusCode::UNAUTHORIZED.into_response(),
    }
}

#[derive(Deserialize)]
struct Login {
    email: String,
    password: String,
}

async fn login(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<Login>,
) -> Response {
    let account = match store::find_by_email(&state.pool, &body.email).await {
        Ok(account) => account,
        Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    };
    let stored = account.as_ref().and_then(|a| a.password_hash.as_deref());
    if let (true, Some(account)) = (hashing::verify(&body.password, stored), &account) {
        let user_agent = headers
            .get(header::USER_AGENT)
            .and_then(|value| value.to_str().ok());
        let session =
            match sessions::create(&state.pool, account.id, false, user_agent, None, Utc::now())
                .await
            {
                Ok(session) => session,
                Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
            };
        let secure = if state.config.cookie_secure() {
            "; Secure"
        } else {
            ""
        };
        (
            StatusCode::OK,
            [(
                header::SET_COOKIE,
                format!(
                    "{}={session}; Path=/; HttpOnly; SameSite=Lax{secure}",
                    sessions::COOKIE
                ),
            )],
        )
            .into_response()
    } else {
        invalid_credentials()
    }
}

fn invalid_credentials() -> Response {
    (
        StatusCode::UNAUTHORIZED,
        Json(serde_json::json!({ "reason": "invalid_credentials" })),
    )
        .into_response()
}

#[derive(Deserialize)]
struct Redeem {
    secret: String,
    password: String,
}

async fn redeem_link(State(state): State<AppState>, Json(body): Json<Redeem>) -> StatusCode {
    match links::redeem(&state.pool, &body.secret, Purpose::Setup, Utc::now()).await {
        Ok(user) => {
            match store::set_password_hash(&state.pool, user, &hashing::hash(&body.password)).await
            {
                Ok(()) => StatusCode::NO_CONTENT,
                Err(_) => StatusCode::INTERNAL_SERVER_ERROR,
            }
        }
        Err(_) => StatusCode::BAD_REQUEST,
    }
}

async fn healthz() -> Json<serde_json::Value> {
    Json(serde_json::json!({ "status": "ok" }))
}

async fn panel(State(state): State<AppState>) -> Json<Panel> {
    Json(panel_for_anonymous(&state.modules))
}

/// The panel as a visitor who is not logged in sees it.
pub fn panel_for_anonymous(modules: &[Module]) -> Panel {
    let mut tiles = Vec::new();
    for module in modules {
        for tile in &module.tiles {
            let public = tile
                .available_with
                .as_deref()
                .and_then(|name| module.rule_for(name))
                .is_some_and(|rule| *rule == Rule::Public);
            if !public && tile.visibility == Visibility::Hidden {
                continue;
            }
            tiles.push(PanelTile {
                id: tile.id.clone(),
                module: module.id.clone(),
                title: tile.title.clone(),
                description: tile.description.clone(),
                icon: tile.icon.clone(),
                route: tile.route.clone(),
                state: if public {
                    TileState::Available
                } else {
                    TileState::LoginRequired
                },
            });
        }
    }
    Panel { tiles }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use skali_module_api::{Permission, Tile};
    use tower::ServiceExt;

    fn modules() -> Vec<Module> {
        vec![
            Module::new("hello")
                .tile(
                    Tile::new("hello")
                        .title("Hello")
                        .available_with("hello.read")
                        .route("/hello"),
                )
                .permissions([Permission::new("read", Rule::Public)]),
            Module::new("board")
                .tile(
                    Tile::new("board")
                        .title("Board")
                        .available_with("board.read"),
                )
                .tile(
                    Tile::new("board-secret")
                        .available_with("board.secret")
                        .visibility(Visibility::Hidden),
                )
                .permissions([
                    Permission::new("read", Rule::LoggedIn),
                    Permission::new("secret", Rule::role("board")),
                ]),
        ]
    }

    fn test_state(pool: PgPool) -> AppState {
        AppState {
            modules: Arc::new(modules()),
            pool,
            config: Config {
                public_url: "http://localhost:8080".to_string(),
                environment: crate::config::Environment::Development,
            },
        }
    }

    /// A state whose database is never reached.
    fn offline_state() -> AppState {
        test_state(PgPool::connect_lazy("postgres://nobody@127.0.0.1:1/none").unwrap())
    }

    async fn get_json(path: &str) -> (StatusCode, serde_json::Value) {
        let response = router(offline_state())
            .oneshot(Request::get(path).body(Body::empty()).unwrap())
            .await
            .unwrap();
        let status = response.status();
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let json = serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null);
        (status, json)
    }

    #[tokio::test]
    async fn the_health_check_answers_ok() {
        let (status, json) = get_json("/api/healthz").await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(json["status"], "ok");
    }

    #[tokio::test]
    async fn a_public_tile_is_available_to_a_visitor() {
        let (status, json) = get_json("/api/panel").await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(json["tiles"][0]["id"], "hello");
        assert_eq!(json["tiles"][0]["state"], "available");
        assert_eq!(json["tiles"][0]["route"], "/hello");
    }

    #[tokio::test]
    async fn a_tile_that_needs_login_is_shown_as_locked() {
        let (_, json) = get_json("/api/panel").await;
        assert_eq!(json["tiles"][1]["id"], "board");
        assert_eq!(json["tiles"][1]["state"], "login_required");
    }

    #[tokio::test]
    async fn a_hidden_tile_is_left_out_for_a_visitor() {
        let (_, json) = get_json("/api/panel").await;
        let ids: Vec<&str> = json["tiles"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["id"].as_str().unwrap())
            .collect();
        assert_eq!(ids, ["hello", "board"]);
    }

    #[tokio::test]
    async fn an_unknown_path_is_not_found() {
        let (status, _) = get_json("/api/nothing").await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }

    async fn post_json(
        state: &AppState,
        path: &str,
        body: serde_json::Value,
    ) -> axum::response::Response {
        router(state.clone())
            .oneshot(
                Request::post(path)
                    .header("content-type", "application/json")
                    .body(Body::from(body.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap()
    }

    async fn state_with_admin(db: &crate::testdb::TestDb, password: &str) -> AppState {
        crate::database::migrate_command(Some(&db.url()), &[])
            .await
            .unwrap();
        let pool = crate::database::pool(Some(&db.url())).await.unwrap();
        let state = test_state(pool);
        let link = crate::auth::admin::create(
            &state.pool,
            "ann@club.example",
            None,
            "http://localhost:8080",
            Utc::now(),
        )
        .await
        .unwrap();
        let secret = link.split_once('#').unwrap().1;
        let response = post_json(
            &state,
            "/api/auth/links/redeem",
            serde_json::json!({ "secret": secret, "password": password }),
        )
        .await;
        assert_eq!(response.status(), StatusCode::NO_CONTENT);
        state
    }

    #[tokio::test]
    async fn an_admin_logs_in_after_redeeming_the_setup_link() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let response = post_json(
            &state,
            "/api/auth/login",
            serde_json::json!({ "email": "  ANN@Club.example ", "password": "correct horse" }),
        )
        .await;
        assert_eq!(response.status(), StatusCode::OK);
    }

    async fn body_of(response: axum::response::Response) -> serde_json::Value {
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null)
    }

    #[tokio::test]
    async fn a_wrong_password_and_an_unknown_email_are_refused_alike() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let wrong = post_json(
            &state,
            "/api/auth/login",
            serde_json::json!({ "email": "ann@club.example", "password": "wrong" }),
        )
        .await;
        let unknown = post_json(
            &state,
            "/api/auth/login",
            serde_json::json!({ "email": "bob@club.example", "password": "correct horse" }),
        )
        .await;
        assert_eq!(wrong.status(), StatusCode::UNAUTHORIZED);
        assert_eq!(unknown.status(), StatusCode::UNAUTHORIZED);
        let expected = serde_json::json!({ "reason": "invalid_credentials" });
        assert_eq!(body_of(wrong).await, expected);
        assert_eq!(body_of(unknown).await, expected);
    }

    fn session_cookie(response: &axum::response::Response) -> String {
        response
            .headers()
            .get(header::SET_COOKIE)
            .expect("a Set-Cookie header")
            .to_str()
            .unwrap()
            .to_string()
    }

    async fn login_as_ann(state: &AppState) -> axum::response::Response {
        post_json(
            state,
            "/api/auth/login",
            serde_json::json!({ "email": "ann@club.example", "password": "correct horse" }),
        )
        .await
    }

    #[tokio::test]
    async fn login_sets_a_new_session_cookie_each_time() {
        let db = crate::testdb::TestDb::new().await;
        let mut state = state_with_admin(&db, "correct horse").await;
        state.config.public_url = "https://club.example".to_string();
        let first = session_cookie(&login_as_ann(&state).await);
        let second = session_cookie(&login_as_ann(&state).await);
        for attribute in ["skali_session=", "HttpOnly", "Secure", "SameSite=Lax"] {
            assert!(first.contains(attribute), "{first}");
        }
        assert_ne!(first, second);
    }

    #[tokio::test]
    async fn the_secure_attribute_is_dropped_for_localhost() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let cookie = session_cookie(&login_as_ann(&state).await);
        assert!(!cookie.contains("Secure"), "{cookie}");
    }

    #[tokio::test]
    async fn only_the_hash_of_the_session_id_is_stored() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let cookie = session_cookie(&login_as_ann(&state).await);
        let id = cookie
            .strip_prefix("skali_session=")
            .unwrap()
            .split(';')
            .next()
            .unwrap();
        let stored: String = sqlx::query_scalar("SELECT id_hash FROM skali.sessions")
            .fetch_one(&state.pool)
            .await
            .unwrap();
        assert_ne!(stored, id);
    }

    #[tokio::test]
    async fn me_returns_the_logged_in_user() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let cookie = session_cookie(&login_as_ann(&state).await);
        let cookie = cookie.split(';').next().unwrap();
        let response = router(state.clone())
            .oneshot(
                Request::get("/api/me")
                    .header(header::COOKIE, cookie)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let json = body_of(response).await;
        assert_eq!(json["email"], "ann@club.example");
        assert_eq!(json["display_name"], "ann");
        assert_eq!(json["is_admin"], true);
        assert!(json["id"].is_number());
    }

    #[tokio::test]
    async fn me_is_unauthorized_for_an_anonymous_visitor() {
        let (status, _) = get_json("/api/me").await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
    }
}
