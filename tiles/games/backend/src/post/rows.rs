//! From the games of a weekend to the rows of the post.

use std::collections::HashMap;

use chrono::{DateTime, FixedOffset, NaiveDate};
use skali_module_api::serde::{Deserialize, Serialize};

use crate::games::Listed;
use crate::source::Status;

#[cfg(test)]
mod tests;

/// What the rows need to know of a game. It reads a game as `games games
/// --json` prints it, and ignores the other fields.
#[derive(Debug, Clone, Deserialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Input {
    pub id: i64,
    pub status: Status,
    pub team: String,
    pub home: Option<String>,
    pub away: Option<String>,
    pub series: Option<String>,
    pub starts_at: DateTime<FixedOffset>,
    pub all_day: bool,
    pub venue: String,
}

impl From<Listed> for Input {
    fn from(game: Listed) -> Input {
        Input {
            id: game.id,
            status: game.status,
            team: game.team,
            home: game.home,
            away: game.away,
            series: game.series,
            starts_at: game.starts_at.fixed_offset(),
            all_day: game.all_day,
            venue: game.venue,
        }
    }
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Row {
    /// The id of the game, or `<id>+<id>` for an internal game.
    pub id: String,
    pub starts_at: DateTime<FixedOffset>,
    pub venue: String,
    pub opponent: Option<String>,
    pub chips: Vec<String>,
    pub series: Option<String>,
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Day {
    pub date: NaiveDate,
    pub rows: Vec<Row>,
}

/// The home games that are not in the post.
#[derive(Debug, Default, PartialEq, Serialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct LeftOut {
    pub cancelled: usize,
    pub all_day: usize,
}

#[derive(Debug, PartialEq)]
pub struct Rows {
    pub days: Vec<Day>,
    pub left_out: LeftOut,
}

/// Lower case, with one space where there were several.
pub fn normalized(text: &str) -> String {
    let words: Vec<&str> = text.split_whitespace().collect();
    words.join(" ").to_lowercase()
}

/// Whether the venue contains one of the home venues.
pub fn is_home(venue: &str, venues: &[String]) -> bool {
    let venue = normalized(venue);
    venues
        .iter()
        .map(|home| normalized(home))
        .any(|home| !home.is_empty() && venue.contains(&home))
}

/// The home games among `games`, as rows grouped by day.
pub fn rows(games: Vec<Input>, venues: &[String]) -> Rows {
    let mut left_out = LeftOut::default();
    let mut listed: Vec<Input> = Vec::new();
    for game in games {
        if !is_home(&game.venue, venues) {
            continue;
        }
        if game.status == Status::Cancelled {
            left_out.cancelled += 1;
        } else if game.all_day {
            left_out.all_day += 1;
        } else {
            listed.push(game);
        }
    }
    listed.sort_by_key(|game| game.starts_at);

    // How often each side is named: our own club is in every game
    let mut named: HashMap<String, usize> = HashMap::new();
    let sides = listed.iter().flat_map(|game| [&game.home, &game.away]);
    for side in sides.flatten() {
        *named.entry(normalized(side)).or_default() += 1;
    }

    let mut days: Vec<Day> = Vec::new();
    let mut merged = vec![false; listed.len()];
    for (at, game) in listed.iter().enumerate() {
        if merged[at] {
            continue;
        }
        let twin =
            (at + 1..listed.len()).find(|&other| !merged[other] && twins(game, &listed[other]));
        let mut row = Row {
            id: game.id.to_string(),
            starts_at: game.starts_at,
            venue: game.venue.clone(),
            opponent: opponent(game, &named),
            chips: vec![game.team.clone()],
            series: game.series.clone(),
        };
        if let Some(other) = twin {
            merged[other] = true;
            row.id = format!("{}+{}", game.id, listed[other].id);
            row.opponent = None;
            row.chips.push(listed[other].team.clone());
        }
        let date = game.starts_at.date_naive();
        match days.last_mut() {
            Some(day) if day.date == date => day.rows.push(row),
            _ => days.push(Day {
                date,
                rows: vec![row],
            }),
        }
    }
    Rows { days, left_out }
}

/// Whether two games are the two entries of one internal game.
fn twins(a: &Input, b: &Input) -> bool {
    a.home.is_some()
        && a.away.is_some()
        && a.team != b.team
        && (a.starts_at, &a.home, &a.away) == (b.starts_at, &b.home, &b.away)
        && normalized(&a.venue) == normalized(&b.venue)
}

/// The side that is not our club: the one named in fewer games. At our own
/// venue we are the home side, so the away side when both are named as often.
fn opponent(game: &Input, named: &HashMap<String, usize>) -> Option<String> {
    let count = |side: &str| named.get(&normalized(side)).copied().unwrap_or_default();
    match (&game.home, &game.away) {
        (Some(home), Some(away)) if count(home) < count(away) => Some(home.clone()),
        (_, away) => away.clone(),
    }
}
