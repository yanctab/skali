use chrono::DateTime;

use super::*;
use crate::post::rows::Row;

fn day(time: &str, chips: &[&str], opponent: Option<&str>) -> Day {
    let starts_at = DateTime::parse_from_rfc3339(time).unwrap();
    Day {
        date: starts_at.date_naive(),
        rows: vec![Row {
            id: "1".to_string(),
            starts_at,
            venue: "Sport Hall".to_string(),
            host: None,
            opponent: opponent.map(str::to_string),
            chips: chips.iter().map(|chip| chip.to_string()).collect(),
            series: None,
        }],
    }
}

#[test]
fn placeholders_are_filled_in_both_languages_and_an_unknown_one_is_refused() {
    let days = [
        day("2027-02-06T10:00:00+01:00", &["P12"], Some("North IF")),
        day("2027-02-07T09:30:00+01:00", &["FU16", "F12"], None),
    ];
    let own = Templates::new(
        Language::Swedish,
        Some("Games:\n{days}"),
        Some("{time} {team} {home} v {away}/{opponent} @{venue}{series}"),
        Some("{weekday} {day}/{monthnum}"),
    )
    .unwrap();
    let defaults = Templates::new(Language::Swedish, None, None, None).unwrap();

    assert_eq!(
        (
            defaults.render(&days, Language::Swedish),
            defaults.heading(days[0].date, Language::English),
            own.render(&days, Language::English),
            Templates::new(Language::Swedish, None, Some("{time} {score}"), None).map(|_| ()),
        ),
        (
            "🏀 Helgens hemmamatcher! 🏀\n\n\
             Lördag 6 feb\n10:00 P12 – North IF\n\n\
             Söndag 7 feb\n09:30 FU16 – F12\n\n\
             Kom och heja! 📣"
                .to_string(),
            "Saturday 6 Feb".to_string(),
            "Games:\n\
             saturday 6/2\n10:00 P12 P12 v North IF/North IF @Sport Hall\n\n\
             sunday 7/2\n09:30 FU16 FU16 v F12/F12 @Sport Hall"
                .to_string(),
            Err("unknown placeholder {score} in the line template".to_string()),
        )
    );
}

#[test]
fn the_subject_names_both_months_of_a_weekend_across_two() {
    let day = |date: &str| date.parse::<NaiveDate>().unwrap();
    assert_eq!(
        subject(
            "Matcher {datum}",
            day("2098-05-31"),
            day("2098-06-01"),
            Language::Swedish
        ),
        "Matcher 31 maj–1 juni"
    );
}

#[test]
fn the_subject_takes_date_and_the_datum_of_one_saved_before() {
    let day = |date: &str| date.parse::<NaiveDate>().unwrap();
    let filled = ["Games {date}", "Games {datum}"].map(|template| {
        assert!(knows_subject(template));
        subject(
            template,
            day("2098-01-03"),
            day("2098-01-04"),
            Language::English,
        )
    });
    assert_eq!(filled, ["Games 3–4 January", "Games 3–4 January"]);
}

/// The line of one row in each of these line templates.
fn lines<const N: usize>(row: Day, templates: [&str; N]) -> [String; N] {
    let days = [row];
    templates.map(|line| {
        let templates =
            Templates::new(Language::Swedish, Some("{days}"), Some(line), Some("")).unwrap();
        templates.render(&days, Language::Swedish)
    })
}

#[test]
fn a_game_without_one_of_our_teams_has_the_two_clubs_as_home_and_away() {
    let mut game = day("2027-02-06T12:00:00+01:00", &[], Some("West IBK"));
    game.rows[0].host = Some("South BK".to_string());

    assert_eq!(
        lines(
            game,
            [
                "{time} {home} – {away}",
                "{time} {team}-{opponent}",
                "{time} {home} v {away}",
            ]
        ),
        [
            "\n12:00 South BK – West IBK",
            "\n12:00 South BK-West IBK",
            "\n12:00 South BK v West IBK",
        ]
    );
}

#[test]
fn a_game_with_only_one_side_named_has_no_dash_left_over() {
    let away = day("2027-02-06T10:00:00+01:00", &[], Some("North IF"));
    let mut home = day("2027-02-06T10:00:00+01:00", &[], None);
    home.rows[0].host = Some("South BK".to_string());
    let neither = day("2027-02-06T10:00:00+01:00", &[], None);
    let templates = ["{time} {home} – {away}", "{time} {away} — {home}"];

    assert_eq!(
        [away, home, neither].map(|row| lines(row, templates)),
        [
            ["\n10:00 North IF", "\n10:00 North IF"],
            ["\n10:00 South BK", "\n10:00 South BK"],
            ["\n10:00", "\n10:00"],
        ]
    );
}
