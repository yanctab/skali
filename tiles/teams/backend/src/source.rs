//! The source of the teams: where the list of them is, and how their pages
//! are read.

use skali_module_api::serde::{Deserialize, Serialize};
use url::Url;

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

/// Why a source is not saved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Invalid {
    /// The address is not a full `http` or `https` URL.
    Address,
    CoachHeadingsEmpty,
    HeadingInBoth,
}

impl Invalid {
    pub fn reason(self) -> &'static str {
        match self {
            Invalid::Address => "address_invalid",
            Invalid::CoachHeadingsEmpty => "coach_headings_empty",
            Invalid::HeadingInBoth => "heading_in_both",
        }
    }
}

/// Whether the URL is written in full: the parser alone would also take
/// `https:club.example`.
fn is_full_url(written: &str) -> bool {
    let written = written.to_ascii_lowercase();
    (written.starts_with("http://") || written.starts_with("https://"))
        && Url::parse(&written).is_ok()
}

/// A heading as it is compared with others: neither case nor a colon at the
/// end matters. Empty for a blank line.
fn heading(written: &str) -> String {
    let written = written.trim();
    let written = written.strip_suffix(':').unwrap_or(written);
    written.trim_end().to_lowercase()
}

impl Source {
    /// The source, if it can be used.
    pub fn checked(self) -> Result<Self, Invalid> {
        if !is_full_url(&self.address) {
            return Err(Invalid::Address);
        }
        let coaches: Vec<String> = self
            .coach_headings
            .iter()
            .map(|written| heading(written))
            .filter(|heading| !heading.is_empty())
            .collect();
        if coaches.is_empty() {
            return Err(Invalid::CoachHeadingsEmpty);
        }
        let mut others = self.other_headings.iter().map(|written| heading(written));
        if others.any(|other| coaches.contains(&other)) {
            return Err(Invalid::HeadingInBoth);
        }
        Ok(self)
    }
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
