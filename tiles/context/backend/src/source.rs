//! The Svenskalag source: the one website the library is filled from.

use skali_module_api::serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Source {
    pub sections: Vec<Section>,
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(crate = "skali_module_api::serde")]
pub enum Interval {
    #[serde(rename = "1d")]
    Day,
    #[serde(rename = "7d")]
    Week,
    #[serde(rename = "30d")]
    Month,
    #[serde(rename = "once")]
    Once,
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

/// What a new source starts with: what holds for any Svenskalag site. There
/// is no catch-all section, so a page that matches none is not fetched.
pub fn defaults() -> Source {
    Source {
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
    }
}
