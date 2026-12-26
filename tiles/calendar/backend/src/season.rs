//! The seasons: half years that are computed, never stored. `VT-26` is
//! 1 January to 30 June 2026, and `HT-26` is 1 July to 31 December.

use std::collections::{BTreeMap, BTreeSet};

use chrono::{Datelike, NaiveDate};
use skali_module_api::serde::Serialize;

/// The first and last day of the season with this name; none when it is not
/// the name of one.
pub fn dates(name: &str) -> Option<(NaiveDate, NaiveDate)> {
    let (half, year) = name.split_once('-')?;
    if year.len() != 2 || !year.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let year = 2000 + year.parse::<i32>().ok()?;
    let day = |month, day| NaiveDate::from_ymd_opt(year, month, day);
    match half {
        "VT" => Some((day(1, 1)?, day(6, 30)?)),
        "HT" => Some((day(7, 1)?, day(12, 31)?)),
        _ => None,
    }
}

/// A season with events in it, and the teams that have them.
#[derive(Debug, Serialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Season {
    pub name: String,
    pub starts_on: NaiveDate,
    pub ends_on: NaiveDate,
    /// Sorted; none when the season has only club events.
    pub teams: Vec<String>,
}

/// The name of the season a day is in; none outside the years that two
/// digits can name.
pub fn name(day: NaiveDate) -> Option<String> {
    let half = if day.month() <= 6 { "VT" } else { "HT" };
    (2000..=2099)
        .contains(&day.year())
        .then(|| format!("{half}-{:02}", day.year() % 100))
}

/// The seasons of these events, the newest first. Each event is its team,
/// empty for a club event, with its first and last day, and is of every
/// season from the one to the other.
pub fn of(events: Vec<(String, NaiveDate, NaiveDate)>) -> Vec<Season> {
    let mut seasons = BTreeMap::<_, (String, BTreeSet<String>)>::new();
    for (team, first, last) in events {
        let mut day = first;
        while day <= last {
            let Some(name) = name(day) else { break };
            let Some((from, to)) = dates(&name) else {
                break;
            };
            let (_, teams) = seasons
                .entry((from, to))
                .or_insert_with(|| (name, BTreeSet::new()));
            if !team.is_empty() {
                teams.insert(team.clone());
            }
            let Some(next) = to.succ_opt() else { break };
            day = next;
        }
    }
    seasons
        .into_iter()
        .rev()
        .map(|((starts_on, ends_on), (name, teams))| Season {
            name,
            starts_on,
            ends_on,
            teams: teams.into_iter().collect(),
        })
        .collect()
}
