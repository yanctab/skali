//! The Svenskalag source: the one website the library is filled from.

use std::collections::HashSet;

use skali_module_api::serde::{Deserialize, Serialize};
use url::Url;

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
    /// The ids of the element that holds a page's text, tried in order: the
    /// site's template decides which a page has.
    pub content_ids: Vec<String>,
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

/// Why a source is not saved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Invalid {
    /// The start address is not an `http` or `https` address.
    StartUrl,
    /// Another address is not an `http` or `https` address.
    OtherUrl,
    /// A pattern of a section or an exclude does not start with `/`.
    Pattern,
    Interval,
    SectionNameEmpty,
    SectionNameTwice,
}

fn is_address(written: &str) -> bool {
    Url::parse(written).is_ok_and(|url| matches!(url.scheme(), "http" | "https"))
}

/// `*:*`, which leaves out a scheme in a path, matches paths only as all do.
fn is_pattern(written: &str) -> bool {
    written.starts_with('/') || written == "*:*"
}

fn trim(value: &mut String) {
    *value = value.trim().to_string();
}

/// Trims the values of a list and leaves out the blank ones.
fn tidy(values: &mut Vec<String>) {
    values.iter_mut().for_each(trim);
    values.retain(|value| !value.is_empty());
}

impl Source {
    /// The source without spaces around its values and without blank
    /// lines, if all of them can be used.
    pub fn checked(mut self) -> Result<Self, Invalid> {
        trim(&mut self.start_url);
        trim(&mut self.user_agent);
        tidy(&mut self.other_urls);
        tidy(&mut self.content_ids);
        tidy(&mut self.excludes);
        tidy(&mut self.cut_at);
        tidy(&mut self.remove);
        if !is_address(&self.start_url) {
            return Err(Invalid::StartUrl);
        }
        if !self.other_urls.iter().all(|url| is_address(url)) {
            return Err(Invalid::OtherUrl);
        }
        let mut names = HashSet::new();
        for section in &mut self.sections {
            trim(&mut section.name);
            trim(&mut section.description);
            tidy(&mut section.patterns);
            if section.name.is_empty() {
                return Err(Invalid::SectionNameEmpty);
            }
            if !names.insert(section.name.as_str()) {
                return Err(Invalid::SectionNameTwice);
            }
            if section.interval == Interval::Unknown {
                return Err(Invalid::Interval);
            }
        }
        let mut patterns = self
            .sections
            .iter()
            .flat_map(|section| &section.patterns)
            .chain(&self.excludes);
        if !patterns.all(|pattern| is_pattern(pattern)) {
            return Err(Invalid::Pattern);
        }
        Ok(self)
    }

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
    "/*/znvy*",
    "/znvy*",
    "/*/profil/*",
    "/*/kalender/*",
    "/*/statistik*",
    "/*/bildgalleri*",
    "*:*",
    "/*/aktivitet/*",
    "/*/truppen*",
    "/*/match/*",
    "/*/formular/*",
    "/cookies",
    "/css/*",
    "/libs/*",
    "/features/*",
    "/js/*",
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
        content_ids: strings(&["contentContainer", "siteCol"]),
        cut_at: strings(&["Skriv ut", "Tjäna pengar till föreningen", "Levererat av"]),
        remove: strings(&["×", "Redigera sidrubrik", "Spara", "Avbryt"]),
    }
}
