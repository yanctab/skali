use super::*;

fn at(time: &str) -> DateTime<FixedOffset> {
    DateTime::parse_from_rfc3339(&format!("{time}:00+01:00")).unwrap()
}

fn game(id: i64, team: &str, sides: (&str, &str), time: &str, venue: &str) -> Input {
    Input {
        id,
        status: Status::Scheduled,
        team: team.to_string(),
        home: Some(sides.0.to_string()),
        away: Some(sides.1.to_string()),
        series: None,
        starts_at: at(time),
        ends_at: None,
        all_day: false,
        venue: venue.to_string(),
    }
}

fn row(id: &str, time: &str, venue: &str, chips: &[&str], opponent: Option<&str>) -> Row {
    Row {
        id: id.to_string(),
        starts_at: at(time),
        venue: venue.to_string(),
        host: None,
        opponent: opponent.map(str::to_string),
        chips: chips.iter().map(|chip| chip.to_string()).collect(),
        series: None,
    }
}

#[test]
fn home_games_become_rows_by_day_with_the_rest_counted() {
    const US: &str = "Example Club";
    let hall = "Sport  Hall, court 2";
    let internal = (US, "Example Club 2");
    let games = vec![
        game(1, "P12", (US, "North IF"), "2027-02-07T12:00", "SPORT HALL"),
        game(2, "F11", ("South BK", US), "2027-02-06T14:00", hall),
        game(3, "FU16", internal, "2027-02-06T10:00", hall),
        game(4, "F12", internal, "2027-02-06T10:00", hall),
        game(5, "P10", (US, "West IK"), "2027-02-06T09:00", "Far Arena"),
        Input {
            status: Status::Cancelled,
            ..game(6, "P11", (US, "East IF"), "2027-02-06T11:00", hall)
        },
        Input {
            all_day: true,
            ..game(7, "P9", (US, "East IF"), "2027-02-06T00:00", hall)
        },
    ];
    let venues = [" sport hall ".to_string()];

    assert_eq!(
        rows(games, &venues),
        Rows {
            days: vec![
                Day {
                    date: at("2027-02-06T10:00").date_naive(),
                    rows: vec![
                        row("3+4", "2027-02-06T10:00", hall, &["FU16", "F12"], None),
                        row("2", "2027-02-06T14:00", hall, &["F11"], Some("South BK")),
                    ],
                },
                Day {
                    date: at("2027-02-07T12:00").date_naive(),
                    rows: vec![row(
                        "1",
                        "2027-02-07T12:00",
                        "SPORT HALL",
                        &["P12"],
                        Some("North IF")
                    )],
                },
            ],
            left_out: LeftOut {
                cancelled: 1,
                all_day: 1
            },
        }
    );
}

#[test]
fn an_internal_game_is_one_row_however_its_entries_name_the_teams() {
    let games = vec![
        game(
            1,
            "F11",
            ("Club Black", "Club FU16 red"),
            "2027-02-06T10:00",
            "Sport hall",
        ),
        game(
            2,
            "F12",
            ("Club FU16 Black", "Club Red"),
            "2027-02-06T10:00",
            "sport  hall",
        ),
        game(
            3,
            "P12",
            ("Club Black", "North IF"),
            "2027-02-06T12:00",
            "Sport hall",
        ),
    ];
    let venues = ["sport hall".to_string()];

    assert_eq!(
        rows(games, &venues).days[0].rows,
        vec![
            row(
                "1+2",
                "2027-02-06T10:00",
                "Sport hall",
                &["F11", "F12"],
                None
            ),
            row(
                "3",
                "2027-02-06T12:00",
                "Sport hall",
                &["P12"],
                Some("North IF")
            ),
        ]
    );
}

#[test]
fn visitors_who_meet_two_of_our_teams_are_named_in_both_rows() {
    let games = vec![
        game(
            1,
            "P2012",
            ("Exempel IF P2012", "Gästlaget FK"),
            "2027-02-06T10:00",
            "Sport hall",
        ),
        game(
            2,
            "Herr",
            ("Exempel IF Herr", "Gästlaget FK"),
            "2027-02-06T12:00",
            "Sport hall",
        ),
    ];
    let venues = ["sport hall".to_string()];

    let opponents: Vec<Option<String>> = rows(games, &venues).days[0]
        .rows
        .iter()
        .map(|row| row.opponent.clone())
        .collect();

    assert_eq!(opponents, vec![Some("Gästlaget FK".to_string()); 2]);
}

#[test]
fn a_club_that_starts_with_its_kind_is_one_club_too() {
    let games = vec![
        game(
            1,
            "P12",
            ("IF Example P12", "North IF"),
            "2027-02-06T10:00",
            "Sport hall",
        ),
        game(
            2,
            "F11",
            ("IF Example F11", "North IF"),
            "2027-02-06T12:00",
            "Sport hall",
        ),
    ];
    let venues = ["sport hall".to_string()];

    let opponents: Vec<Option<String>> = rows(games, &venues).days[0]
        .rows
        .iter()
        .map(|row| row.opponent.clone())
        .collect();

    assert_eq!(opponents, vec![Some("North IF".to_string()); 2]);
}

#[test]
fn a_single_home_game_names_the_visitors() {
    let games = vec![game(
        1,
        "P12",
        ("Example Club P12", "North IF P12"),
        "2027-02-06T10:00",
        "Sport hall",
    )];
    let venues = ["sport hall".to_string()];

    assert_eq!(
        rows(games, &venues).days[0].rows[0].opponent.as_deref(),
        Some("North IF P12")
    );
}

fn opponents(games: Vec<Input>) -> Vec<Option<String>> {
    let venues = ["sport hall".to_string()];
    rows(games, &venues).days[0]
        .rows
        .iter()
        .map(|row| row.opponent.clone())
        .collect()
}

#[test]
fn our_short_club_name_with_the_team_after_it_is_not_the_opponent() {
    let games = vec![
        game(
            1,
            "P12",
            ("ABC P12", "Guest FK"),
            "2027-02-06T10:00",
            "Sport hall",
        ),
        game(
            2,
            "Women",
            ("ABC Women", "Guest FK"),
            "2027-02-06T12:00",
            "Sport hall",
        ),
    ];

    assert_eq!(opponents(games), vec![Some("Guest FK".to_string()); 2]);
}

#[test]
fn the_side_that_alone_ends_with_our_team_is_ours() {
    let games = vec![
        game(
            1,
            "P12",
            ("Example P12", "Guest FK"),
            "2027-02-06T10:00",
            "Sport hall",
        ),
        game(
            2,
            "F11",
            ("BK Example F11", "Guest FK"),
            "2027-02-06T12:00",
            "Sport hall",
        ),
    ];

    assert_eq!(opponents(games), vec![Some("Guest FK".to_string()); 2]);
}

#[test]
fn when_both_sides_end_with_our_team_the_visitors_are_named() {
    let games = vec![
        game(
            1,
            "P12",
            ("ABC P12", "North P12"),
            "2027-02-06T10:00",
            "Sport hall",
        ),
        game(
            2,
            "P14",
            ("ABC P14", "North P14"),
            "2027-02-06T12:00",
            "Sport hall",
        ),
    ];

    assert_eq!(
        opponents(games),
        vec![Some("North P12".to_string()), Some("North P14".to_string())]
    );
}

#[test]
fn a_game_without_our_team_counts_clubs_as_before() {
    let games = vec![
        game(
            1,
            "",
            ("South BK", "Example Club"),
            "2027-02-06T10:00",
            "Sport hall",
        ),
        game(
            2,
            "",
            ("Example Club", "North IF"),
            "2027-02-06T12:00",
            "Sport hall",
        ),
    ];

    // The post shows both sides of such a game; the home games as a whole
    // still name an opponent
    let named: Vec<Option<String>> = by_day(games)[0]
        .games
        .iter()
        .map(|game| game.opponent.clone())
        .collect();
    assert_eq!(
        named,
        vec![Some("South BK".to_string()), Some("North IF".to_string())]
    );
}

#[test]
fn a_game_without_one_of_our_teams_has_both_sides_as_they_stand() {
    let sides = ("South BK", "West IBK");
    let games = vec![game(1, "", sides, "2027-02-06T12:00", "Sport Hall")];
    let days = rows(games, &["Sport Hall".to_string()]).days;

    let row = &days[0].rows[0];
    assert_eq!(
        (
            row.host.as_deref(),
            row.opponent.as_deref(),
            row.chips.len()
        ),
        (Some("South BK"), Some("West IBK"), 0)
    );
}

#[test]
fn a_shorter_name_is_used_for_each_side_of_a_game_without_one_of_our_teams() {
    let sides = ("South BK", "West IBK");
    let games = vec![game(1, "", sides, "2027-02-06T12:00", "Sport Hall")];
    let mut days = rows(games, &["Sport Hall".to_string()]).days;
    let names = Names {
        home: Some("South".to_string()),
        away: Some("West".to_string()),
    };

    let changed = rename(&mut days, &HashMap::from([("1".to_string(), names)]));

    let row = &days[0].rows[0];
    assert_eq!(
        (changed, row.host.as_deref(), row.opponent.as_deref()),
        (Ok(2), Some("South"), Some("West"))
    );
}
