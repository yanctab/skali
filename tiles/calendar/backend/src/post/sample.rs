//! The made-up games a look is previewed with: two days, with teams of
//! different names, so that both chip colours show.

use chrono::{DateTime, NaiveDate};

use super::rows::{Day, Row};

/// A day, and its rows as hour, teams and opponent.
type Made<'a> = (&'a str, &'a [(&'a str, &'a [&'a str], &'a str)]);

/// How many games there are to draw at most, and when no number is given.
pub const MOST: u64 = 12;
pub const USUAL: u64 = 5;

/// A weekend of the most games, the earliest of each day first.
const DAYS: [Made; 2] = [
    (
        "2027-02-06",
        &[
            ("10:00", &["P12"], "North IF"),
            ("11:30", &["F11"], "South BK"),
            ("14:00", &["P14", "F14"], "West IBK"),
            ("15:30", &["F13"], "River SK"),
            ("17:00", &["P15"], "Hill Hawks"),
            ("18:30", &["F16"], "Old Town BK"),
        ],
    ),
    (
        "2027-02-07",
        &[
            ("09:00", &["F12"], "East Wolves"),
            ("13:15", &["P10"], "Lake City IF"),
            ("14:45", &["P11"], "Harbour IK"),
            ("16:00", &["F10"], "Forest IF"),
            ("17:30", &["P13"], "Valley BK"),
            ("19:00", &["F15"], "Bridge IBK"),
        ],
    ),
];

/// A weekend of `games` games, at most [`MOST`], the first day taking the odd
/// one.
pub fn days(games: u64) -> Vec<Day> {
    let games = games as usize;
    DAYS.into_iter()
        .zip([games.div_ceil(2), games / 2])
        .filter(|(_, count)| *count > 0)
        .filter_map(|((date, rows), count)| {
            let date: NaiveDate = date.parse().ok()?;
            let rows = rows
                .iter()
                .take(count)
                .filter_map(|(hour, teams, opponent)| {
                    let starts_at = format!("{date}T{hour}:00+01:00");
                    Some(Row {
                        id: starts_at.clone(),
                        starts_at: DateTime::parse_from_rfc3339(&starts_at).ok()?,
                        venue: "Sport Hall".to_string(),
                        opponent: Some(opponent.to_string()),
                        chips: teams.iter().map(|team| team.to_string()).collect(),
                        series: None,
                    })
                })
                .collect();
            Some(Day { date, rows })
        })
        .collect()
}
