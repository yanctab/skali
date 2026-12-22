//! The panel as one visitor sees it.

use serde::Serialize;
use skali_module_api::{Module, Visibility};

use std::collections::HashMap;

use super::access::{decide_tile, Decision};
use super::store::{PanelTexts, Section, TileSetting};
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
    pub icon: Option<String>,
    pub route: Option<String>,
    pub state: TileState,
    /// False when an admin turned the tile off; only admins see such tiles.
    pub enabled: bool,
    /// The section an admin put the tile in.
    pub section: Option<i64>,
}

/// One group of tiles. The leading group, of the tiles in no section, has
/// neither an id nor a title.
#[derive(Debug, Serialize)]
pub struct PanelSection {
    pub id: Option<i64>,
    pub title: Option<String>,
    pub tiles: Vec<PanelTile>,
}

#[derive(Debug, Serialize)]
pub struct Panel {
    pub admin: bool,
    pub sections: Vec<PanelSection>,
}

/// What `GET /api/panel` answers: the tiles and the panel's texts.
#[derive(Debug, Serialize)]
pub struct PanelAnswer {
    #[serde(flatten)]
    panel: Panel,
    #[serde(flatten)]
    texts: PanelTexts,
}

/// The panel with its texts. While the welcome section is off, only an admin
/// gets the section's texts; everyone gets the name.
pub fn with_texts(panel: Panel, mut texts: PanelTexts) -> PanelAnswer {
    if !texts.show_welcome && !panel.admin {
        texts.label = None;
        texts.heading = None;
        texts.description = None;
    }
    PanelAnswer { panel, texts }
}

/// Every tile with its state for `principal`, grouped by section. Hidden
/// tiles are left out for whoever may not use them, and empty sections for
/// whoever is not an admin.
pub fn panel_for(
    principal: &Principal,
    modules: &[Module],
    sections: &[Section],
    settings: &HashMap<String, TileSetting>,
) -> Panel {
    let is_admin = matches!(principal, Principal::User(user) if user.is_admin);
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
                section: settings.get(&tile.id).and_then(|setting| setting.section),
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
    Panel {
        admin: is_admin,
        sections: group(tiles, sections, is_admin),
    }
}

/// The leading group, when it has tiles, then the sections in their order.
/// Tiles keep the order they come in.
fn group(mut tiles: Vec<PanelTile>, sections: &[Section], is_admin: bool) -> Vec<PanelSection> {
    let mut ordered: Vec<&Section> = sections.iter().collect();
    ordered.sort_by_key(|section| (section.position, section.id));
    let mut groups = Vec::new();
    for section in ordered {
        let (members, rest) = tiles
            .into_iter()
            .partition(|tile| tile.section == Some(section.id));
        tiles = rest;
        let group = PanelSection {
            id: Some(section.id),
            title: Some(section.title.clone()),
            tiles: members,
        };
        if is_admin || !group.tiles.is_empty() {
            groups.push(group);
        }
    }
    // What is left is in no section, or in one removed after the tile settings
    // were read and before `sections` was.
    if !tiles.is_empty() {
        for tile in &mut tiles {
            tile.section = None;
        }
        let leading = PanelSection {
            id: None,
            title: None,
            tiles,
        };
        groups.insert(0, leading);
    }
    groups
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

    fn tiles(panel: &Panel) -> impl Iterator<Item = &PanelTile> {
        panel.sections.iter().flat_map(|section| &section.tiles)
    }

    fn states(panel: &Panel) -> Vec<(&str, &TileState)> {
        tiles(panel)
            .map(|tile| (tile.id.as_str(), &tile.state))
            .collect()
    }

    #[test]
    fn a_logged_in_non_admin_sees_tiles_as_not_permitted_and_hidden_ones_left_out() {
        let panel = panel_for(&user(false), &modules(), &[], &HashMap::new());
        assert_eq!(states(&panel), [("board", &TileState::NotPermitted)]);
    }

    #[test]
    fn an_admin_sees_hidden_tiles_too() {
        let panel = panel_for(&user(true), &modules(), &[], &HashMap::new());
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
        let for_bob = panel_for(&user(false), &modules(), &[], &off());
        let for_admin = panel_for(&user(true), &modules(), &[], &off());
        let admin_board = tiles(&for_admin).find(|t| t.id == "board").unwrap();
        assert_eq!((tiles(&for_bob).count(), admin_board.enabled), (0, false));
    }

    #[test]
    fn a_turned_off_tile_keeps_its_grants_for_when_it_is_turned_on_again() {
        let mut settings = off();
        settings.get_mut("board").unwrap().enabled = true;
        let panel = panel_for(&user(false), &modules(), &[], &settings);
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
        let panel = panel_for(&user(false), &modules(), &[], &settings);
        assert_eq!(states(&panel), [("secret", &TileState::NotPermitted)]);
    }

    #[test]
    fn a_visitor_sees_a_locked_tile_as_login_required() {
        let settings = HashMap::from([(
            "secret".to_string(),
            setting(Some(Visibility::Locked), None),
        )]);
        let panel = panel_for(&Principal::Anonymous, &modules(), &[], &settings);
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
        let panel = panel_for(&user(true), &modules, &[], &settings);
        let ids: Vec<&str> = tiles(&panel).map(|tile| tile.id.as_str()).collect();
        assert_eq!(ids, ["d", "c", "a", "b"]);
    }

    fn section(id: i64, title: &str, position: i32) -> Section {
        Section {
            id,
            title: title.to_string(),
            position,
        }
    }

    fn in_section(section: i64, position: Option<i32>) -> TileSetting {
        TileSetting {
            section: Some(section),
            ..setting(None, position)
        }
    }

    type Group<'a> = (Option<i64>, Option<&'a str>, Vec<&'a str>);

    fn groups(panel: &Panel) -> Vec<Group<'_>> {
        panel
            .sections
            .iter()
            .map(|section| {
                let ids = section.tiles.iter().map(|tile| tile.id.as_str()).collect();
                (section.id, section.title.as_deref(), ids)
            })
            .collect()
    }

    #[test]
    fn tiles_without_a_section_lead_and_sections_and_tiles_follow_position_then_build_order() {
        let modules = vec![Module::new("club")
            .tile(Tile::new("a"))
            .tile(Tile::new("b"))
            .tile(Tile::new("c"))
            .tile(Tile::new("d"))
            .tile(Tile::new("e"))];
        let sections = [section(1, "AI", 1), section(2, "Admin", 0)];
        let settings = HashMap::from([
            ("a".to_string(), in_section(1, None)),
            ("b".to_string(), in_section(2, None)),
            ("d".to_string(), in_section(1, Some(0))),
            ("e".to_string(), in_section(2, None)),
        ]);
        let panel = panel_for(&user(true), &modules, &sections, &settings);
        assert_eq!(
            groups(&panel),
            [
                (None, None, vec!["c"]),
                (Some(2), Some("Admin"), vec!["b", "e"]),
                (Some(1), Some("AI"), vec!["d", "a"]),
            ]
        );
    }

    #[test]
    fn empty_sections_are_dropped_for_a_non_admin_and_kept_for_an_admin() {
        let sections = [section(1, "AI", 0)];
        let titles = |is_admin| {
            panel_for(&user(is_admin), &modules(), &sections, &HashMap::new())
                .sections
                .into_iter()
                .map(|section| section.title)
                .collect::<Vec<_>>()
        };
        assert_eq!(
            (titles(false), titles(true)),
            (vec![None], vec![None, Some("AI".to_string())])
        );
    }
}
