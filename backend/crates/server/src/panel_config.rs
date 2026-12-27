//! The panel config file, `panel-<variant>.json`: the panel's layout, set
//! when skali is built. Parsing is pure; the build hands in the file's
//! bytes and the tile ids of the build. It says nothing about users,
//! groups or grants: who may use a tile is never decided here.

use std::collections::HashMap;
use std::fmt::Display;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use skali_module_api::{Module, Tile, Visibility};

use crate::language::Language;

/// The panel's layout: the name, the header, the tiles outside any section
/// and the sections, each in file order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PanelLayout {
    pub name: String,
    /// The language the deployment starts in; none means English.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub language: Option<Language>,
    #[serde(default)]
    pub header: Header,
    #[serde(default)]
    pub tiles: Vec<TileEntry>,
    #[serde(default)]
    pub sections: Vec<Section>,
}

impl PanelLayout {
    /// Whether the panel has the tile with this id.
    pub fn lists(&self, tile_id: &str) -> bool {
        let sectioned = self.sections.iter().flat_map(|section| &section.tiles);
        self.tiles
            .iter()
            .chain(sectioned)
            .any(|entry| entry.id == tile_id)
    }

    /// The tiles of `modules` that are not on the panel, in the order the
    /// build declares them.
    pub fn unlisted<'a>(&'a self, modules: &'a [Module]) -> impl Iterator<Item = &'a Tile> {
        modules
            .iter()
            .flat_map(|module| &module.tiles)
            .filter(|tile| !self.lists(&tile.id))
    }
}

#[cfg(any(test, feature = "testing"))]
impl PanelLayout {
    /// Every tile of `modules` without a section, for tests.
    pub(crate) fn of_all(modules: &[Module]) -> PanelLayout {
        PanelLayout {
            name: "Example Club".to_string(),
            language: None,
            header: Header::default(),
            tiles: modules
                .iter()
                .flat_map(|module| &module.tiles)
                .map(|tile| TileEntry {
                    id: tile.id.clone(),
                    visibility: None,
                })
                .collect(),
            sections: Vec::new(),
        }
    }
}

/// The welcome section. Its texts are kept while it is not shown.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Header {
    pub label: Option<String>,
    pub heading: Option<String>,
    pub description: Option<String>,
    pub shown: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Section {
    pub title: String,
    pub tiles: Vec<TileEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TileEntry {
    pub id: String,
    /// What someone who may not use the tile sees; none means the tile's
    /// own declaration.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub visibility: Option<Visibility>,
}

/// Reads the config of a build that has the tiles `tile_ids`. Returns
/// every problem found, each with where it is. Malformed JSON is reported
/// alone, since nothing in it can be checked.
pub fn parse(json: &[u8], tile_ids: &[&str]) -> Result<PanelLayout, Vec<String>> {
    let value: Value =
        serde_json::from_slice(json).map_err(|error| vec![format!("malformed JSON: {error}")])?;
    let mut check = Check {
        tile_ids,
        listed: HashMap::new(),
        problems: Vec::new(),
    };
    check.config(&value);
    if !check.problems.is_empty() {
        return Err(check.problems);
    }
    // From the bytes, not the value: the value has silently kept the last
    // of a field given twice, which serde refuses here.
    serde_json::from_slice(json).map_err(|error| vec![error.to_string()])
}

/// Walks the whole config, so that one problem does not hide the next.
struct Check<'a> {
    tile_ids: &'a [&'a str],
    /// Where each tile was first listed.
    listed: HashMap<String, String>,
    problems: Vec<String>,
}

impl Check<'_> {
    fn report(&mut self, at: &str, problem: impl Display) {
        self.problems.push(format!("{at}: {problem}"));
    }

    fn object<'v>(
        &mut self,
        at: &str,
        value: &'v Value,
        allowed: &[&str],
    ) -> Option<&'v Map<String, Value>> {
        let Some(object) = value.as_object() else {
            self.report(at, "must be an object");
            return None;
        };
        for field in object.keys() {
            if !allowed.contains(&field.as_str()) {
                let allowed = allowed.join(", ");
                self.report(
                    at,
                    format_args!("unknown field '{field}' (allowed: {allowed})"),
                );
            }
        }
        Some(object)
    }

    fn required<'v>(
        &mut self,
        at: &str,
        object: &'v Map<String, Value>,
        field: &str,
    ) -> Option<&'v Value> {
        let value = object.get(field);
        if value.is_none() {
            self.report(at, format_args!("missing field '{field}'"));
        }
        value
    }

    fn text<'v>(&mut self, at: &str, value: &'v Value) -> Option<&'v str> {
        let text = value.as_str();
        if text.is_none() {
            self.report(at, "must be a text");
        }
        text
    }

    fn list<'v>(&mut self, at: &str, value: &'v Value) -> &'v [Value] {
        match value.as_array() {
            Some(list) => list,
            None => {
                self.report(at, "must be a list");
                &[]
            }
        }
    }

    fn config(&mut self, value: &Value) {
        const AT: &str = "the config";
        let fields = ["name", "language", "header", "tiles", "sections"];
        let Some(config) = self.object(AT, value, &fields) else {
            return;
        };
        if let Some(name) = self.required(AT, config, "name") {
            self.text("name", name);
        }
        if let Some(language) = config.get("language") {
            if Option::<Language>::deserialize(language).is_err() {
                self.report("language", "must be \"en\" or \"sv\"");
            }
        }
        if let Some(header) = config.get("header") {
            self.header(header);
        }
        if let Some(tiles) = config.get("tiles") {
            self.tiles("tiles", tiles);
        }
        if let Some(sections) = config.get("sections") {
            for (index, section) in self.list("sections", sections).iter().enumerate() {
                self.section(&format!("sections[{index}]"), section);
            }
        }
    }

    fn header(&mut self, value: &Value) {
        let fields = ["label", "heading", "description", "shown"];
        let Some(header) = self.object("header", value, &fields) else {
            return;
        };
        for field in ["label", "heading", "description"] {
            if let Some(text) = header.get(field).filter(|text| !text.is_null()) {
                self.text(&format!("header.{field}"), text);
            }
        }
        if let Some(shown) = self.required("header", header, "shown") {
            if !shown.is_boolean() {
                self.report("header.shown", "must be true or false");
            }
        }
    }

    fn section(&mut self, at: &str, value: &Value) {
        let Some(section) = self.object(at, value, &["title", "tiles"]) else {
            return;
        };
        if let Some(title) = self.required(at, section, "title") {
            let at = format!("{at}.title");
            if self
                .text(&at, title)
                .is_some_and(|title| title.trim().is_empty())
            {
                self.report(&at, "the title is empty or blank");
            }
        }
        if let Some(tiles) = self.required(at, section, "tiles") {
            self.tiles(&format!("{at}.tiles"), tiles);
        }
    }

    fn tiles(&mut self, at: &str, value: &Value) {
        for (index, tile) in self.list(at, value).iter().enumerate() {
            self.tile(&format!("{at}[{index}]"), tile);
        }
    }

    fn tile(&mut self, at: &str, value: &Value) {
        let Some(tile) = self.object(at, value, &["id", "visibility"]) else {
            return;
        };
        if let Some(id) = self.required(at, tile, "id") {
            if let Some(id) = self.text(&format!("{at}.id"), id) {
                self.tile_id(at, id);
            }
        }
        if let Some(visibility) = tile.get("visibility") {
            if Option::<Visibility>::deserialize(visibility).is_err() {
                self.report(
                    &format!("{at}.visibility"),
                    "must be \"locked\" or \"hidden\"",
                );
            }
        }
    }

    fn tile_id(&mut self, at: &str, id: &str) {
        if let Some(first) = self.listed.get(id) {
            let problem = format!("tile '{id}' is listed twice (first at {first})");
            self.report(at, problem);
            return;
        }
        self.listed.insert(id.to_string(), at.to_string());
        if !self.tile_ids.contains(&id) {
            let known = self.tile_ids.join(", ");
            self.report(
                at,
                format_args!("unknown tile '{id}' (the build has: {known})"),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TILES: [&str; 3] = ["news", "results", "chores"];

    #[test]
    fn a_valid_config_gives_the_layout_in_file_order() {
        let layout = parse(
            br#"{
                "name": "Example Club",
                "header": {"label": "Members", "heading": "Welcome",
                           "description": "All in one place", "shown": true},
                "tiles": [{"id": "news"}],
                "sections": [
                    {"title": "Games", "tiles": [{"id": "results", "visibility": "hidden"}]},
                    {"title": "About", "tiles": [{"id": "chores", "visibility": "locked"}]}
                ]
            }"#,
            &TILES,
        )
        .expect("a valid config");

        assert_eq!(
            serde_json::to_value(layout).unwrap(),
            serde_json::json!({
                "name": "Example Club",
                "header": {"label": "Members", "heading": "Welcome",
                           "description": "All in one place", "shown": true},
                "tiles": [{"id": "news"}],
                "sections": [
                    {"title": "Games", "tiles": [{"id": "results", "visibility": "hidden"}]},
                    {"title": "About", "tiles": [{"id": "chores", "visibility": "locked"}]}
                ]
            })
        );
    }

    fn problems(json: &str) -> Vec<String> {
        parse(json.as_bytes(), &TILES).expect_err("an invalid config")
    }

    #[test]
    fn malformed_json_is_reported_with_its_place() {
        let problems = problems("{\n  \"name\": \"Example Club\",\n}");
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert!(problems[0].starts_with("malformed JSON: "), "{problems:?}");
        assert!(problems[0].contains("line 3"), "{problems:?}");
    }

    #[test]
    fn every_problem_is_reported_with_what_and_where() {
        let found = problems(
            r#"{
                "name": "Example Club",
                "grants": [],
                "language": "xx",
                "header": {"shown": true, "colour": "red"},
                "tiles": [{"id": "news", "users": ["a"]}, {"id": "nosuch"}],
                "sections": [
                    {"title": " ", "tiles": [{"id": "news"}], "groups": []},
                    {"title": "", "tiles": []}
                ]
            }"#,
        );
        assert_eq!(
            found,
            [
                "the config: unknown field 'grants' (allowed: name, language, header, tiles, sections)",
                "language: must be \"en\" or \"sv\"",
                "header: unknown field 'colour' (allowed: label, heading, description, shown)",
                "tiles[0]: unknown field 'users' (allowed: id, visibility)",
                "tiles[1]: unknown tile 'nosuch' (the build has: news, results, chores)",
                "sections[0]: unknown field 'groups' (allowed: title, tiles)",
                "sections[0].title: the title is empty or blank",
                "sections[0].tiles[0]: tile 'news' is listed twice (first at tiles[0])",
                "sections[1].title: the title is empty or blank",
            ]
        );
    }

    #[test]
    fn missing_fields_and_wrong_types_are_reported_together() {
        let found = problems(
            r#"{
                "header": {"label": 1},
                "tiles": {},
                "sections": [{"tiles": ["news", {"visibility": "secret"}]}]
            }"#,
        );
        assert_eq!(
            found,
            [
                "the config: missing field 'name'",
                "header.label: must be a text",
                "header: missing field 'shown'",
                "tiles: must be a list",
                "sections[0]: missing field 'title'",
                "sections[0].tiles[0]: must be an object",
                "sections[0].tiles[1]: missing field 'id'",
                "sections[0].tiles[1].visibility: must be \"locked\" or \"hidden\"",
            ]
        );
    }

    #[test]
    fn a_header_turned_off_keeps_its_texts_and_a_tile_may_be_left_out() {
        let layout = parse(
            br#"{"name": "Example Club", "header": {"heading": "Welcome", "shown": false}}"#,
            &TILES,
        )
        .expect("no tile of the build has to be listed");
        assert!(!layout.header.shown);
        assert_eq!(layout.header.heading.as_deref(), Some("Welcome"));
    }

    #[test]
    fn the_tiles_of_the_build_a_layout_does_not_list_come_in_declaration_order() {
        let modules = [
            Module::new("games")
                .tile(Tile::new("results"))
                .tile(Tile::new("news")),
            Module::new("chores").tile(Tile::new("chores")),
        ];
        let layout = parse(
            br#"{"name": "Example Club",
                 "sections": [{"title": "Games", "tiles": [{"id": "news"}]}]}"#,
            &TILES,
        )
        .expect("a valid config");

        let unlisted: Vec<&str> = layout
            .unlisted(&modules)
            .map(|tile| tile.id.as_str())
            .collect();
        assert_eq!(unlisted, ["results", "chores"]);
    }

    #[test]
    fn the_language_is_kept_and_left_out_when_not_given() {
        let language = |json: &str| {
            let layout = parse(json.as_bytes(), &TILES).expect("a valid config");
            serde_json::to_value(layout)
                .unwrap()
                .get("language")
                .cloned()
        };
        assert_eq!(
            [
                language(r#"{"name": "Example Club", "language": "sv"}"#),
                language(r#"{"name": "Example Club"}"#),
            ],
            [Some("sv".into()), None]
        );
    }

    #[test]
    fn a_field_given_twice_is_refused() {
        let problems = problems(r#"{"name": "Example Club", "tiles": [], "tiles": []}"#);
        assert!(
            problems[0].contains("duplicate field `tiles`"),
            "{problems:?}"
        );
    }
}
