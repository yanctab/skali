//! The HTTP API. For now: a health check and the panel.
//!
//! There is no login yet, so every visitor is anonymous: a tile is
//! `available` when its permission is public and `login_required`
//! otherwise. Hidden tiles are left out for visitors who may not use them.

use std::sync::Arc;

use axum::extract::State;
use axum::routing::get;
use axum::{Json, Router};
use serde::Serialize;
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

pub fn router(modules: Vec<Module>) -> Router {
    Router::new()
        .route("/api/healthz", get(healthz))
        .route("/api/panel", get(panel))
        .with_state(Arc::new(modules))
}

async fn healthz() -> Json<serde_json::Value> {
    Json(serde_json::json!({ "status": "ok" }))
}

async fn panel(State(modules): State<Arc<Vec<Module>>>) -> Json<Panel> {
    Json(panel_for_anonymous(&modules))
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

    async fn get_json(path: &str) -> (StatusCode, serde_json::Value) {
        let response = router(modules())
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
}
