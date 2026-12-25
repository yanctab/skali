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
/// end matters.
fn heading(written: &str) -> String {
    let written = written.strip_suffix(':').unwrap_or(written);
    written.trim_end().to_lowercase()
}

/// Trims the values of a list and leaves out the blank ones.
fn tidy(values: &mut Vec<String>) {
    values
        .iter_mut()
        .for_each(|value| *value = value.trim().to_string());
    values.retain(|value| !value.is_empty());
}

impl Source {
    /// How skali names itself when it reads the site. It is no setting.
    // Nothing is fetched yet: the sync is the first to use it
    #[cfg_attr(not(test), expect(dead_code))]
    pub fn user_agent(&self) -> String {
        format!(
            "skali-crawler/{} (+{})",
            env!("CARGO_PKG_VERSION"),
            self.address
        )
    }

    /// The source without spaces around its values and without blank lines,
    /// if it can be used.
    pub fn checked(mut self) -> Result<Self, Invalid> {
        self.address = self.address.trim().to_string();
        tidy(&mut self.coach_headings);
        tidy(&mut self.other_headings);
        if !is_full_url(&self.address) {
            return Err(Invalid::Address);
        }
        if self.coach_headings.is_empty() {
            return Err(Invalid::CoachHeadingsEmpty);
        }
        let coaches: Vec<String> = self.coach_headings.iter().map(|h| heading(h)).collect();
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_user_agent_names_skali_and_the_address() {
        let source = Source {
            address: "https://club.example/our-teams".to_string(),
            ..defaults()
        };
        assert_eq!(
            source.user_agent(),
            "skali-crawler/0.1.0 (+https://club.example/our-teams)"
        );
    }
}
