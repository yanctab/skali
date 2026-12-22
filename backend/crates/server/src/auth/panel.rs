//! The panel as one visitor sees it.

use serde::Serialize;
use skali_module_api::{Module, Visibility};

use std::collections::HashMap;

use super::access::{decide_tile, Decision};
use super::store::TileSetting;
use super::Principal;

#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TileState {
    Available,
    LoginRequired,
    NotPermitted,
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
    /// False when an admin turned the tile off; only admins see such tiles.
    pub enabled: bool,
}

#[derive(Debug, Serialize)]
pub struct Panel {
    pub tiles: Vec<PanelTile>,
}

/// Every tile with its state for `principal`. Hidden tiles are left out
/// for whoever may not use them.
pub fn panel_for(
    principal: &Principal,
    modules: &[Module],
    settings: &HashMap<String, TileSetting>,
) -> Panel {
    let mut tiles = Vec::new();
    for module in modules {
        for tile in &module.tiles {
            let rule = tile
                .available_with
                .as_deref()
                .and_then(|name| module.rule_for(name));
            let grants = settings
                .get(&tile.id)
                .map_or(&[][..], |setting| setting.grants.as_slice());
            let enabled = settings.get(&tile.id).is_none_or(|setting| setting.enabled);
            let is_admin = matches!(principal, Principal::User(user) if user.is_admin);
            if !enabled && !is_admin {
                continue;
            }
            let decision = decide_tile(principal, rule, grants);
            let state = match decision {
                Decision::Allow => TileState::Available,
                Decision::LoginRequired => TileState::LoginRequired,
                Decision::Forbidden => TileState::NotPermitted,
            };
            let visibility = settings
                .get(&tile.id)
                .and_then(|setting| setting.visibility)
                .unwrap_or(tile.visibility);
            if state != TileState::Available && visibility == Visibility::Hidden {
                continue;
            }
            tiles.push(PanelTile {
                id: tile.id.clone(),
                module: module.id.clone(),
                title: tile.title.clone(),
                description: tile.description.clone(),
                icon: tile.icon.clone(),
                route: tile.route.clone(),
                state,
                enabled,
            });
        }
    }
    // Stable: tiles without a position keep their build order, after the positioned ones.
    tiles.sort_by_key(|tile| {
        settings
            .get(&tile.id)
            .and_then(|setting| setting.position)
            .map_or((true, 0), |position| (false, position))
    });
    Panel { tiles }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::access::Grant;
    use crate::auth::UserPrincipal;
    use skali_module_api::Tile;

    fn modules() -> Vec<Module> {
        vec![Module::new("board")
            .tile(Tile::new("board"))
            .tile(Tile::new("secret").visibility(Visibility::Hidden))]
    }

    fn user(is_admin: bool) -> Principal {
        Principal::User(UserPrincipal {
            id: 1,
            email: "bob@club.example".to_string(),
            display_name: "bob".to_string(),
            is_admin,
            groups: Vec::new(),
            scoped_roles: Vec::new(),
        })
    }

    fn off() -> HashMap<String, TileSetting> {
        HashMap::from([(
            "board".to_string(),
            TileSetting {
                section: None,
                enabled: false,
                grants: vec![Grant::LoggedIn],
                visibility: None,
                position: None,
            },
        )])
    }

    fn states(panel: &Panel) -> Vec<(&str, &TileState)> {
        panel
            .tiles
            .iter()
            .map(|tile| (tile.id.as_str(), &tile.state))
            .collect()
    }

    #[test]
    fn a_logged_in_non_admin_sees_tiles_as_not_permitted_and_hidden_ones_left_out() {
        let panel = panel_for(&user(false), &modules(), &HashMap::new());
        assert_eq!(states(&panel), [("board", &TileState::NotPermitted)]);
    }

    #[test]
    fn an_admin_sees_hidden_tiles_too() {
        let panel = panel_for(&user(true), &modules(), &HashMap::new());
        assert_eq!(
            states(&panel),
            [
                ("board", &TileState::Available),
                ("secret", &TileState::Available)
            ]
        );
    }

    #[test]
    fn a_turned_off_tile_is_left_out_for_non_admins_and_shown_to_admins_as_not_enabled() {
        let for_bob = panel_for(&user(false), &modules(), &off());
        let for_admin = panel_for(&user(true), &modules(), &off());
        let admin_board = for_admin.tiles.iter().find(|t| t.id == "board").unwrap();
        assert_eq!((for_bob.tiles.len(), admin_board.enabled), (0, false));
    }

    #[test]
    fn a_turned_off_tile_keeps_its_grants_for_when_it_is_turned_on_again() {
        let mut settings = off();
        settings.get_mut("board").unwrap().enabled = true;
        let panel = panel_for(&user(false), &modules(), &settings);
        assert_eq!(states(&panel), [("board", &TileState::Available)]);
    }

    fn setting(visibility: Option<Visibility>, position: Option<i32>) -> TileSetting {
        TileSetting {
            section: None,
            enabled: true,
            grants: Vec::new(),
            visibility,
            position,
        }
    }

    #[test]
    fn a_visibility_override_replaces_what_the_tile_declares() {
        let settings = HashMap::from([
            ("board".to_string(), setting(Some(Visibility::Hidden), None)),
            (
                "secret".to_string(),
                setting(Some(Visibility::Locked), None),
            ),
        ]);
        let panel = panel_for(&user(false), &modules(), &settings);
        assert_eq!(states(&panel), [("secret", &TileState::NotPermitted)]);
    }

    #[test]
    fn a_visitor_sees_a_locked_tile_as_login_required() {
        let settings = HashMap::from([(
            "secret".to_string(),
            setting(Some(Visibility::Locked), None),
        )]);
        let panel = panel_for(&Principal::Anonymous, &modules(), &settings);
        assert_eq!(
            states(&panel),
            [
                ("board", &TileState::LoginRequired),
                ("secret", &TileState::LoginRequired)
            ]
        );
    }

    #[test]
    fn tiles_are_ordered_by_stored_position_then_by_build_order() {
        let modules = vec![Module::new("club")
            .tile(Tile::new("a"))
            .tile(Tile::new("b"))
            .tile(Tile::new("c"))
            .tile(Tile::new("d"))];
        let settings = HashMap::from([
            ("c".to_string(), setting(None, Some(1))),
            ("d".to_string(), setting(None, Some(0))),
        ]);
        let panel = panel_for(&user(true), &modules, &settings);
        let ids: Vec<&str> = panel.tiles.iter().map(|tile| tile.id.as_str()).collect();
        assert_eq!(ids, ["d", "c", "a", "b"]);
    }
}
