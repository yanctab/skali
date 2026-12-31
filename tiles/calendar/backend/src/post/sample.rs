//! The made-up games a look is previewed with: two days, with teams of
//! different names, so that both chip colours show.

use chrono::{DateTime, NaiveDate};

use super::names::Language;
use super::rows::{Day, Row};

/// A made-up club to meet, as named in English and in Swedish.
type Opponent<'a> = (&'a str, &'a str);

/// A day, and its rows as hour, teams and opponent.
type Made<'a> = (&'a str, &'a [(&'a str, &'a [&'a str], Opponent<'a>)]);

/// How many games there are to draw at most, and when no number is given.
pub const MOST: u64 = 12;
pub const USUAL: u64 = 5;

/// A weekend of the most games, the earliest of each day first.
const DAYS: [Made; 2] = [
    (
        "2027-02-06",
        &[
            ("10:00", &["P12"], ("North IF", "Norra IF")),
            ("11:30", &["F11"], ("South BK", "Södra BK")),
            ("14:00", &["P14", "F14"], ("West IBK", "Västra IBK")),
            ("15:30", &["F13"], ("River SK", "Älvens SK")),
            ("17:00", &["P15"], ("Hill Hawks", "Backhökarna")),
            ("18:30", &["F16"], ("Old Town BK", "Gamla Stans BK")),
        ],
    ),
    (
        "2027-02-07",
        &[
            ("09:00", &["F12"], ("East Wolves", "Östra Vargarna")),
            ("13:15", &["P10"], ("Lake City IF", "Sjöstadens IF")),
            ("14:45", &["P11"], ("Harbour IK", "Hamnens IK")),
            ("16:00", &["F10"], ("Forest IF", "Skogens IF")),
            ("17:30", &["P13"], ("Valley BK", "Dalens BK")),
            ("19:00", &["F15"], ("Bridge IBK", "Brons IBK")),
        ],
    ),
];

/// A weekend of `games` games, at most [`MOST`], the first day taking the odd
/// one. The opponents are named in `language`.
pub fn days(games: u64, language: Language) -> Vec<Day> {
    let games = games as usize;
    DAYS.into_iter()
        .zip([games.div_ceil(2), games / 2])
        .filter(|(_, count)| *count > 0)
        .filter_map(|((date, rows), count)| {
            let date: NaiveDate = date.parse().ok()?;
            let rows = rows
                .iter()
                .take(count)
                .filter_map(|(hour, teams, (english, swedish))| {
                    let starts_at = format!("{date}T{hour}:00+01:00");
                    Some(Row {
                        id: starts_at.clone(),
                        starts_at: DateTime::parse_from_rfc3339(&starts_at).ok()?,
                        venue: "Sport Hall".to_string(),
                        host: None,
                        opponent: Some(match language {
                            Language::English => english.to_string(),
                            Language::Swedish => swedish.to_string(),
                        }),
                        chips: teams.iter().map(|team| team.to_string()).collect(),
                        series: None,
                    })
                })
                .collect();
            Some(Day { date, rows })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Those the made-up games of a weekend are against, in this language.
    fn opponents(language: Language) -> Vec<String> {
        days(MOST, language)
            .into_iter()
            .flat_map(|day| day.rows)
            .filter_map(|row| row.opponent)
            .collect()
    }

    #[test]
    fn the_made_up_names_are_those_of_the_language() {
        let (english, swedish) = (opponents(Language::English), opponents(Language::Swedish));

        assert_eq!(
            (&english[..2], &swedish[..2], swedish.len()),
            (
                &["North IF".to_string(), "South BK".to_string()][..],
                &["Norra IF".to_string(), "Södra BK".to_string()][..],
                12
            )
        );
        assert!(swedish.iter().all(|name| !english.contains(name)));
    }
}
