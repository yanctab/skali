//! From the games of a weekend to the rows of the post.

use std::collections::{HashMap, HashSet};

use chrono::{DateTime, FixedOffset, NaiveDate};
use skali_module_api::serde::{Deserialize, Serialize};

use crate::events::Listed;
use crate::source::Status;

#[cfg(test)]
mod tests;

/// What the rows need to know of a game. It reads a game written with the
/// fields of the calendar's events, and ignores the others.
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
    /// The post does not tell it, so a games file may leave it out.
    pub ends_at: Option<DateTime<FixedOffset>>,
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
            ends_at: Some(game.ends_at.fixed_offset()),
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
    /// The home side of a game without one of our teams, which has no chip to
    /// stand for it; `opponent` is then the away side.
    pub host: Option<String>,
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

/// Shorter names for the two sides of a row, in one post only.
#[derive(Debug, Default, Deserialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Names {
    /// The side drawn as our team.
    pub home: Option<String>,
    /// The side drawn as whom it meets.
    pub away: Option<String>,
}

/// The most characters a shorter name has.
pub const NAME_MOST: usize = 60;

/// Why the shorter names are not used.
#[derive(Debug, PartialEq)]
pub enum Misnamed {
    /// A name is blank or longer than `NAME_MOST`.
    Name,
    /// No row of the post has this id.
    Row(String),
}

/// Puts the shorter names in the rows they are for, in the picture and the
/// text made of these rows. A side the row does not have stays without.
///
/// Answers how many names of the rows it has changed.
pub fn rename(days: &mut [Day], names: &HashMap<String, Names>) -> Result<usize, Misnamed> {
    let written = names
        .values()
        .flat_map(|names| [&names.home, &names.away])
        .flatten();
    for name in written {
        let letters = name.trim().chars().count();
        if letters == 0 || letters > NAME_MOST {
            return Err(Misnamed::Name);
        }
    }
    let rows = || days.iter().flat_map(|day| &day.rows);
    if let Some(id) = names.keys().find(|id| rows().all(|row| row.id != **id)) {
        return Err(Misnamed::Row(id.clone()));
    }
    let mut changed = 0;
    for row in days.iter_mut().flat_map(|day| &mut day.rows) {
        let Some(Names { home, away }) = names.get(&row.id) else {
            continue;
        };
        // A game without one of our teams has its home side in place of a team
        let first = row.chips.first_mut().or(row.host.as_mut());
        if let (Some(short), Some(team)) = (home, first) {
            *team = short.trim().to_string();
            changed += 1;
        }
        // An internal game has a second team in place of an opponent
        let other = row.opponent.as_mut().or(row.chips.get_mut(1));
        if let (Some(short), Some(other)) = (away, other) {
            *other = short.trim().to_string();
            changed += 1;
        }
    }
    Ok(changed)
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

/// A home game: its entry, and for an internal game the entry of the other
/// team.
pub struct HomeGame {
    pub entry: Input,
    pub other: Option<Input>,
    pub opponent: Option<String>,
}

impl HomeGame {
    /// Our team, or both of an internal game.
    pub fn teams(&self) -> Vec<String> {
        let entries = std::iter::once(&self.entry).chain(&self.other);
        // A feed's match without a team in its title has none
        entries
            .map(|entry| entry.team.clone())
            .filter(|team| !team.is_empty())
            .collect()
    }

    /// The host and the opponent. A game without one of our teams has no
    /// opponent of ours: both clubs are told as the game has them.
    pub fn sides(&self) -> (Option<String>, Option<String>) {
        if self.teams().is_empty() {
            (self.entry.home.clone(), self.entry.away.clone())
        } else {
            (None, self.opponent.clone())
        }
    }
}

pub struct HomeDay {
    pub date: NaiveDate,
    pub games: Vec<HomeGame>,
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
    let days = by_day(listed)
        .into_iter()
        .map(|day| Day {
            date: day.date,
            rows: day.games.into_iter().map(row).collect(),
        })
        .collect();
    Rows { days, left_out }
}

fn row(game: HomeGame) -> Row {
    let chips = game.teams();
    let (host, opponent) = game.sides();
    let HomeGame { entry, other, .. } = game;
    Row {
        id: match other {
            Some(other) => format!("{}+{}", entry.id, other.id),
            None => entry.id.to_string(),
        },
        starts_at: entry.starts_at,
        venue: entry.venue,
        host,
        opponent,
        chips,
        series: entry.series,
    }
}

/// The home games by day, the earliest first, with the two entries of an
/// internal game as one.
pub fn by_day(mut home: Vec<Input>) -> Vec<HomeDay> {
    home.sort_by_key(|game| game.starts_at);

    // In how many games each club is named: ours is in every game
    let mut named: HashMap<String, usize> = HashMap::new();
    for game in &home {
        let sides = [&game.home, &game.away].into_iter().flatten();
        let clubs: HashSet<String> = sides.map(|side| club(side, &game.team)).collect();
        for club in clubs {
            *named.entry(club).or_default() += 1;
        }
    }

    let mut days: Vec<HomeDay> = Vec::new();
    let mut merged = vec![false; home.len()];
    for (at, entry) in home.iter().enumerate() {
        if merged[at] {
            continue;
        }
        let twin = (at + 1..home.len()).find(|&other| !merged[other] && twins(entry, &home[other]));
        if let Some(other) = twin {
            merged[other] = true;
        }
        let game = HomeGame {
            entry: entry.clone(),
            other: twin.map(|other| home[other].clone()),
            opponent: match twin {
                Some(_) => None,
                None => opponent(entry, &named),
            },
        };
        let date = entry.starts_at.date_naive();
        match days.last_mut() {
            Some(day) if day.date == date => day.games.push(game),
            _ => days.push(HomeDay {
                date,
                games: vec![game],
            }),
        }
    }
    days
}

/// Whether two home games are the two entries of one internal game. A home
/// venue has one game at a time, so the sides need not be named the same. A
/// cancelled entry is not one game with a scheduled one, and all-day entries,
/// such as a cup two of our teams play in, stay one per team.
fn twins(a: &Input, b: &Input) -> bool {
    !a.team.is_empty()
        && !b.team.is_empty()
        && a.team != b.team
        && !a.all_day
        && !b.all_day
        && a.status == b.status
        && a.starts_at == b.starts_at
        && normalized(&a.venue) == normalized(&b.venue)
}

/// The side without our team at its end, as whole words: `ABC P12` without
/// `P12` is `abc`. A side that is only the team, or an empty team, is kept.
fn without_team(side: &str, team: &str) -> String {
    let side = normalized(side);
    let team = normalized(team);
    match side
        .strip_suffix(&team)
        .and_then(|rest| rest.strip_suffix(' '))
    {
        Some(rest) if !team.is_empty() => rest.to_string(),
        _ => side,
    }
}

/// Whether the side ends with our team, as whole words.
fn ends_with_team(side: &str, team: &str) -> bool {
    !normalized(team).is_empty() && without_team(side, team) != normalized(side)
}

/// The club of a side, without our team at its end: its first word, so that
/// `North IF P12` and `North IF Seniors` are one club. A word of up to three
/// letters is the kind of club, as in `IK North`, so the next word is part of
/// the name too.
fn club(side: &str, team: &str) -> String {
    let side = without_team(side, team);
    let mut words = side.split(' ');
    match (words.next(), words.next()) {
        (Some(first), Some(second)) if first.chars().count() <= 3 => format!("{first} {second}"),
        (first, _) => first.unwrap_or_default().to_string(),
    }
}

/// The side that is not our club. When only one side ends with our team, it
/// is ours. Otherwise the one whose club is in fewer games; at our own venue
/// we are the home side, so the away side when both are in as many.
fn opponent(game: &Input, named: &HashMap<String, usize>) -> Option<String> {
    let team = &game.team;
    let count = |side: &str| named.get(&club(side, team)).copied().unwrap_or_default();
    match (&game.home, &game.away) {
        (Some(home), Some(away)) if ends_with_team(home, team) != ends_with_team(away, team) => {
            if ends_with_team(home, team) {
                Some(away.clone())
            } else {
                Some(home.clone())
            }
        }
        (Some(home), Some(away)) if count(home) < count(away) => Some(home.clone()),
        (_, away) => away.clone(),
    }
}
