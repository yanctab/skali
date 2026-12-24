//! The made-up games a look is previewed with: two days, with teams of
//! different names, so that both chip colours show.

use chrono::{DateTime, NaiveDate};

use super::rows::{Day, Row};

/// A day, and its rows as hour, teams and opponent.
type Made<'a> = (&'a str, &'a [(&'a str, &'a [&'a str], &'a str)]);

const DAYS: [Made; 2] = [
    (
        "2027-02-06",
        &[
            ("10:00", &["P12"], "North IF"),
            ("11:30", &["F11"], "South BK"),
            ("14:00", &["P14", "F14"], "West IBK"),
        ],
    ),
    (
        "2027-02-07",
        &[
            ("09:00", &["F12"], "East Wolves"),
            ("13:15", &["P10"], "Lake City IF"),
        ],
    ),
];

pub fn days() -> Vec<Day> {
    DAYS.into_iter()
        .filter_map(|(date, rows)| {
            let date: NaiveDate = date.parse().ok()?;
            let rows = rows
                .iter()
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
