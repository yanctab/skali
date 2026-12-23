//! The panel config file, `panel-<variant>.json`: the panel's layout, set
//! when skali is built. Parsing is pure; the build hands in the file's
//! bytes and the tile ids of the build. It says nothing about users,
//! groups or grants: who may use a tile is never decided here.

use serde::{Deserialize, Serialize};
use skali_module_api::Visibility;

/// The panel's layout: the name, the header, the tiles outside any section
/// and the sections, each in file order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PanelLayout {
    pub name: String,
    #[serde(default)]
    pub header: Header,
    #[serde(default)]
    pub tiles: Vec<TileEntry>,
    #[serde(default)]
    pub sections: Vec<Section>,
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

/// Reads the config of a build that has the tiles `tile_ids`.
pub fn parse(json: &[u8], tile_ids: &[&str]) -> Result<PanelLayout, Vec<String>> {
    serde_json::from_slice(json).map_err(|error| vec![error.to_string()])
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
}
