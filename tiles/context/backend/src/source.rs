//! The Svenskalag source: the one website the library is filled from.

use skali_module_api::serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Source {
    pub start_url: String,
    pub other_urls: Vec<String>,
    pub sections: Vec<Section>,
    pub excludes: Vec<String>,
    /// The pause between two requests.
    pub pause_ms: u32,
    /// The most pages one run fetches.
    pub max_pages: u32,
    /// Blank until saved, which fills in the default.
    pub user_agent: String,
    /// The id of the element that holds a page's text.
    pub content_id: String,
    /// From such a line on, a page's text is left out.
    pub cut_at: Vec<String>,
    /// Such a line is left out.
    pub remove: Vec<String>,
}

/// A part of the site and how often it is fetched.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Section {
    pub name: String,
    pub description: String,
    pub patterns: Vec<String>,
    pub interval: Interval,
}

/// How often the pages of a section are fetched: `1d`, `7d`, `30d` or
/// `once`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(crate = "skali_module_api::serde", from = "String", into = "String")]
pub enum Interval {
    Day,
    Week,
    Month,
    Once,
    /// What the caller wrote is none of them; such a source is not saved.
    Unknown,
}

impl Interval {
    pub fn as_str(self) -> &'static str {
        match self {
            Interval::Day => "1d",
            Interval::Week => "7d",
            Interval::Month => "30d",
            Interval::Once => "once",
            Interval::Unknown => "unknown",
        }
    }
}

impl From<String> for Interval {
    fn from(written: String) -> Self {
        [
            Interval::Day,
            Interval::Week,
            Interval::Month,
            Interval::Once,
        ]
        .into_iter()
        .find(|interval| interval.as_str() == written)
        .unwrap_or(Interval::Unknown)
    }
}

impl From<Interval> for String {
    fn from(interval: Interval) -> Self {
        interval.as_str().to_string()
    }
}

impl Source {
    /// Fills in the User-Agent of a source that has none.
    pub fn named(mut self) -> Self {
        if self.user_agent.is_empty() {
            self.user_agent = format!(
                "skali-crawler/{} (+{})",
                env!("CARGO_PKG_VERSION"),
                self.start_url
            );
        }
        self
    }
}

fn strings(values: &[&str]) -> Vec<String> {
    values.iter().map(ToString::to_string).collect()
}

fn section(name: &str, description: &str, patterns: &[&str], interval: Interval) -> Section {
    Section {
        name: name.to_string(),
        description: description.to_string(),
        patterns: strings(patterns),
        interval,
    }
}

/// The pages about people, and what is no text to read.
const EXCLUDES: &[&str] = &[
    "/*/truppen*",
    "/*/spelare*",
    "/*/profil*",
    "/*/statistik*",
    "/*/bilder*",
    "/*/galleri*",
    "/*/kalender/*",
    "/*/match/*",
    "/*/matcher/*",
    "/*/aktivitet/*",
    "/formular/*",
    "/*/formular/*",
    "/cdn-cgi/*",
    "/cookies",
    "/juridik/cookies",
    "/css/*",
    "/js/*",
    "/libs/*",
    "/features/*",
    "*:*",
];

/// What a new source starts with: what holds for any Svenskalag site. There
/// is no catch-all section, so a page that matches none is not fetched.
pub fn defaults() -> Source {
    Source {
        start_url: String::new(),
        other_urls: Vec::new(),
        sections: vec![
            section(
                "News articles",
                "Single news articles",
                &["/*/nyheter/*"],
                Interval::Month,
            ),
            section(
                "Calendars",
                "Trainings, games and other dates",
                &["/kalender", "/*/kalender"],
                Interval::Day,
            ),
            section(
                "News lists",
                "The lists of the latest news",
                &["/nyheter", "/*/nyheter"],
                Interval::Day,
            ),
            section(
                "Fixed pages",
                "Pages about the club, such as fees and rules",
                &["/sida/*"],
                Interval::Week,
            ),
            section(
                "Team and start pages",
                "The start page, the teams and the contacts",
                &["/", "/lag", "/kontakt"],
                Interval::Day,
            ),
        ],
        excludes: strings(EXCLUDES),
        pause_ms: 1500,
        max_pages: 400,
        user_agent: String::new(),
        content_id: "contentContainer".to_string(),
        cut_at: strings(&["Skriv ut", "Levererat av"]),
        remove: Vec::new(),
    }
}
