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

/// What the form starts from before a source is saved. A saved source keeps
/// its own values when these change. There is no default address.
pub fn defaults() -> Source {
    let strings = |values: &[&str]| values.iter().map(ToString::to_string).collect();
    Source {
        address: String::new(),
        coach_headings: strings(&["Tränare", "Assisterande tränare", "Coacher", "Ledare"]),
        other_headings: strings(&["Kontaktperson", "Administratör", "Information"]),
        pause_ms: 1500,
    }
}
