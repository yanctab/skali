//! Where the games of a season come from: the source kind and its settings.

use skali_module_api::serde::{Deserialize, Serialize};

const DEFAULT_TIMEZONE: &str = "Europe/Stockholm";

/// A source kind with its settings.
#[derive(Debug, Serialize, Deserialize)]
#[serde(
    crate = "skali_module_api::serde",
    tag = "kind",
    rename_all = "lowercase"
)]
pub enum Source {
    Svenskalag(Svenskalag),
}

/// What it takes to read a Svenskalag calendar.
#[derive(Debug, Serialize, Deserialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Svenskalag {
    /// The address of the calendar feed; it can carry a private key.
    pub url: String,
    #[serde(default)]
    pub team_suffix: String,
    /// Plain words that mark a title as a cup game.
    #[serde(default)]
    pub cup_words: Vec<String>,
    /// The timezone of the feed's local times.
    #[serde(default = "default_timezone")]
    pub timezone: String,
}

fn default_timezone() -> String {
    DEFAULT_TIMEZONE.to_string()
}
