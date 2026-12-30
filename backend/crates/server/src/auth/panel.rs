//! The panel as one visitor sees it.

use serde::Serialize;
use skali_module_api::{Module, NoteTone, Tile, Visibility};

use std::collections::HashMap;

use super::access::{decide_tile, Decision};
use super::store::TileSetting;
use super::Principal;
use crate::language::Language;
use crate::{PanelLayout, TileEntry};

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
    /// Always null: a section of the panel config has no id.
    pub section: Option<i64>,
    /// What the tile says on its card; [`panel_for`] leaves it empty.
    pub note: Option<PanelNote>,
}

#[derive(Debug, Serialize)]
pub struct PanelNote {
    pub text: String,
    pub tone: NoteTone,
}

/// One group of tiles. The leading group, of the tiles in no section, has no
/// title. No group has an id: a section of the panel config has none.
#[derive(Debug, Serialize)]
pub struct PanelSection {
    pub id: Option<i64>,
    pub title: Option<String>,
    pub tiles: Vec<PanelTile>,
}

/// What `GET /api/panel` answers. The name and the header's texts are those
/// of the panel config, `None` when it gives none or a blank one.
#[derive(Debug, Serialize)]
pub struct Panel {
    pub admin: bool,
    pub name: Option<String>,
    pub label: Option<String>,
    pub heading: Option<String>,
    pub description: Option<String>,
    /// False when the config turns the header off; then only an admin gets its
    /// texts.
    pub show_welcome: bool,
    pub sections: Vec<PanelSection>,
}

/// The panel of `layout` for `principal`, with the tiles' texts in `language`:
/// every tile it lists with its state, in the layout's sections and order. Only whether a tile is on and who was granted it comes
/// from `settings`. A hidden tile is left out for whoever may not use it, a
/// switched-off one and one without a page for whoever is not an admin, and an
/// empty section for everyone.
pub fn panel_for(
    principal: &Principal,
    modules: &[Module],
    layout: &PanelLayout,
    settings: &HashMap<String, TileSetting>,
    language: Language,
) -> Panel {
    let is_admin = matches!(principal, Principal::User(user) if user.is_admin);
    let built: HashMap<&str, (&Module, &Tile)> = modules
        .iter()
        .flat_map(|module| module.tiles.iter().map(move |tile| (module, tile)))
        .map(|(module, tile)| (tile.id.as_str(), (module, tile)))
        .collect();
    let drawn = |entry: &TileEntry| {
        let &(module, tile) = built.get(entry.id.as_str())?;
        let rule = tile
            .available_with
            .as_deref()
            .and_then(|name| module.rule_for(name));
        let setting = settings.get(&tile.id);
        let grants = setting.map_or(&[][..], |setting| setting.grants.as_slice());
        let enabled = setting.is_none_or(|setting| setting.enabled);
        // A tile without a page is there to be granted, which an admin does on
        // the panel's edit view
        if (!enabled || tile.route.is_none()) && !is_admin {
            return None;
        }
        let state = match decide_tile(principal, rule, grants) {
            Decision::Allow => TileState::Available,
            Decision::LoginRequired => TileState::LoginRequired,
            Decision::Forbidden => TileState::NotPermitted,
        };
        let visibility = entry.visibility.unwrap_or(tile.visibility);
        if state != TileState::Available && visibility == Visibility::Hidden {
            return None;
        }
        Some(PanelTile {
            id: tile.id.clone(),
            module: module.id.clone(),
            title: tile.title_for(language.code()).to_string(),
            description: tile.description_for(language.code()).to_string(),
            icon: tile.icon.clone(),
            route: tile.route.clone(),
            state,
            enabled,
            section: None,
            note: None,
        })
    };
    let leading = (None, &layout.tiles);
    let titled = layout
        .sections
        .iter()
        .map(|section| (Some(&section.title), &section.tiles));
    let sections = std::iter::once(leading)
        .chain(titled)
        .map(|(title, entries)| PanelSection {
            id: None,
            title: title.cloned(),
            tiles: entries.iter().filter_map(drawn).collect(),
        })
        .filter(|section| !section.tiles.is_empty())
        .collect();
    let header = &layout.header;
    let header_text = |text: &Option<String>| {
        text.as_deref()
            .filter(|_| header.shown || is_admin)
            .and_then(unless_blank)
    };
    Panel {
        admin: is_admin,
        name: unless_blank(&layout.name),
        label: header_text(&header.label),
        heading: header_text(&header.heading),
        description: header_text(&header.description),
        show_welcome: header.shown,
        sections,
    }
}

fn unless_blank(text: &str) -> Option<String> {
    (!text.trim().is_empty()).then(|| text.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::access::Grant;
    use crate::auth::UserPrincipal;
    use skali_module_api::Tile;

    fn modules() -> Vec<Module> {
        let tile = |id: &str| Tile::new(id).route(format!("/{id}"));
        vec![Module::new("club")
            .tile(tile("board"))
            .tile(tile("secret").visibility(Visibility::Hidden))
            .tile(tile("news"))
            .tile(tile("unlisted"))]
    }

    /// Not in the order the build declares the tiles.
    fn layout() -> PanelLayout {
        layout_of(
            r#"{"name": "Example Club",
                "tiles": [{"id": "news"}],
                "sections": [
                    {"title": "Office", "tiles": [{"id": "secret"}, {"id": "board"}]},
                    {"title": "Later", "tiles": []}
                ]}"#,
        )
    }

    fn layout_of(json: &str) -> PanelLayout {
        serde_json::from_str(json).expect("a layout")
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

    fn anonymous(layout: &PanelLayout) -> Panel {
        let principal = Principal::Anonymous;
        panel_for(
            &principal,
            &modules(),
            layout,
            &HashMap::new(),
            Language::En,
        )
    }

    fn off(tile: &str) -> HashMap<String, TileSetting> {
        HashMap::from([(tile.to_string(), setting(false, Vec::new()))])
    }

    fn setting(enabled: bool, grants: Vec<Grant>) -> TileSetting {
        TileSetting { enabled, grants }
    }

    fn panel(principal: &Principal, settings: &HashMap<String, TileSetting>) -> Panel {
        panel_for(principal, &modules(), &layout(), settings, Language::En)
    }

    fn tiles(panel: &Panel) -> impl Iterator<Item = &PanelTile> {
        panel.sections.iter().flat_map(|section| &section.tiles)
    }

    fn states(panel: &Panel) -> Vec<(&str, &TileState)> {
        tiles(panel)
            .map(|tile| (tile.id.as_str(), &tile.state))
            .collect()
    }

    fn groups(panel: &Panel) -> Vec<(Option<&str>, Vec<&str>)> {
        panel
            .sections
            .iter()
            .map(|section| {
                let ids = section.tiles.iter().map(|tile| tile.id.as_str()).collect();
                (section.title.as_deref(), ids)
            })
            .collect()
    }

    #[test]
    fn sections_and_tiles_follow_the_config_and_tiles_outside_a_section_lead() {
        // An admin may use everything: no tile is left out for access
        assert_eq!(
            groups(&panel(&user(true), &HashMap::new())),
            [
                (None, vec!["news"]),
                (Some("Office"), vec!["secret", "board"])
            ]
        );
    }

    #[test]
    fn a_tile_the_config_does_not_list_never_appears_not_even_to_an_admin() {
        let panel = panel(&user(true), &HashMap::new());
        assert!(tiles(&panel).all(|tile| tile.id != "unlisted"));
    }

    #[test]
    fn empty_sections_are_left_out_for_everyone() {
        let titles = |principal| {
            panel(&principal, &HashMap::new())
                .sections
                .into_iter()
                .map(|section| section.title)
                .collect::<Vec<_>>()
        };
        let both = [None, Some("Office".to_string())];
        assert_eq!(titles(user(true)), both);
        assert_eq!(titles(Principal::Anonymous), both);
    }

    #[test]
    fn a_marking_in_the_config_goes_before_what_the_tile_declares() {
        let layout = layout_of(
            r#"{"name": "Example Club", "tiles": [
                {"id": "board", "visibility": "hidden"},
                {"id": "secret", "visibility": "locked"},
                {"id": "news"}
            ]}"#,
        );
        let panel = anonymous(&layout);
        assert_eq!(
            states(&panel),
            [
                ("secret", &TileState::LoginRequired),
                ("news", &TileState::LoginRequired)
            ]
        );
    }

    #[test]
    fn a_logged_in_non_admin_sees_tiles_as_not_permitted_and_hidden_ones_left_out() {
        assert_eq!(
            states(&panel(&user(false), &HashMap::new())),
            [
                ("news", &TileState::NotPermitted),
                ("board", &TileState::NotPermitted)
            ]
        );
    }

    #[test]
    fn a_turned_off_tile_is_left_out_for_non_admins_and_shown_to_admins_as_not_enabled() {
        let for_bob = panel(&user(false), &off("news"));
        let for_visitor = panel(&Principal::Anonymous, &off("news"));
        let for_admin = panel(&user(true), &off("news"));
        let admin_news = tiles(&for_admin).find(|t| t.id == "news").unwrap();
        assert!(tiles(&for_bob).all(|tile| tile.id != "news"));
        assert!(tiles(&for_visitor).all(|tile| tile.id != "news"));
        assert!(!admin_news.enabled);
    }

    #[test]
    fn a_granted_tile_is_available() {
        let settings =
            HashMap::from([("secret".to_string(), setting(true, vec![Grant::LoggedIn]))]);
        assert_eq!(
            states(&panel(&user(false), &settings))[1],
            ("secret", &TileState::Available)
        );
    }

    fn texts(panel: &Panel) -> (Option<&str>, [Option<&str>; 3], bool) {
        (
            panel.name.as_deref(),
            [&panel.label, &panel.heading, &panel.description].map(Option::as_deref),
            panel.show_welcome,
        )
    }

    fn with_header(header: &str, principal: &Principal) -> Panel {
        let layout = layout_of(&format!(
            r#"{{"name": "Example Club", "header": {header}}}"#
        ));
        panel_for(
            principal,
            &modules(),
            &layout,
            &HashMap::new(),
            Language::En,
        )
    }

    const HEADER: &str = r#"{"label": "Members", "heading": "Welcome",
        "description": "All in one place", "shown": SHOWN}"#;

    const TEXTS: [Option<&str>; 3] = [Some("Members"), Some("Welcome"), Some("All in one place")];

    #[test]
    fn a_visitor_gets_the_name_and_the_header_texts_of_the_config() {
        let header = HEADER.replace("SHOWN", "true");
        let panel = with_header(&header, &Principal::Anonymous);
        assert_eq!(texts(&panel), (Some("Example Club"), TEXTS, true));
    }

    #[test]
    fn a_header_turned_off_gives_its_texts_to_an_admin_only() {
        let header = HEADER.replace("SHOWN", "false");
        assert_eq!(
            texts(&with_header(&header, &user(false))),
            (Some("Example Club"), [None; 3], false)
        );
        assert_eq!(
            texts(&with_header(&header, &user(true))),
            (Some("Example Club"), TEXTS, false)
        );
    }

    #[test]
    fn a_blank_name_or_header_text_counts_as_none() {
        let layout =
            layout_of(r#"{"name": " ", "header": {"label": "", "heading": "  ", "shown": true}}"#);
        let panel = anonymous(&layout);
        assert_eq!(texts(&panel), (None, [None; 3], true));
    }
}
