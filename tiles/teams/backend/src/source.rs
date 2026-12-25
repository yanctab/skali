//! The source of the teams: where the list of them is, and how their pages
//! are read.

use skali_module_api::serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Source {
    /// The full address of the page that lists the teams.
    pub address: String,
    /// A line that is one of these starts a list of coaches.
    pub coach_headings: Vec<String>,
    /// A line that is one of these ends such a list.
    pub other_headings: Vec<String>,
    /// The pause between two requests.
    pub pause_ms: u32,
}
