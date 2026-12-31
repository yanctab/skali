//! Coaches and teams picked on the game schedule, through the real router.

mod common;

use common::{accounts, team, with_teams};
use skali_module_api::serde_json::{json, Value};
use skali_testing::{run, Caller, TestApp};

/// Kim coaches P12 and F11, Bo coaches F11 and P9, and Ann, who has no user,
/// P7. P12, F11 and P9 play at the same time in three halls; P7 plays the day
/// after. Its admin, and a visitor who is given the game schedule.
async fn schedule() -> (TestApp, Caller, Caller) {
    let mut teams = vec![
        team(1, "P12", &["Kim Berg"]),
        team(2, "F11", &["Kim Berg", "Bo Ek"]),
        team(3, "P9", &["Bo Ek"]),
        team(4, "P7", &["Ann Sten"]),
    ];
    for (team, coach, user) in [(0, 0, 5), (1, 0, 5), (1, 1, 6), (2, 0, 6)] {
        teams[team].coaches[coach].user = Some(user);
    }
    let app = with_teams(teams).await;
    let admin = app.admin().await;
    accounts(&app, &[(5, "Kim Berg"), (6, "Bo Ek")]).await;
    for (team, hall, day) in [
        ("P12", "North Hall", 10),
        ("F11", "South Hall", 10),
        ("P9", "West Hall", 10),
        ("P7", "North Hall", 11),
    ] {
        add(&app, &admin, team, hall, day, 10).await;
    }
    app.grant_to_public("games").await;
    let visitor = app.anonymous();
    (app, admin, visitor)
}

/// A match of an hour on a day of August 2098.
async fn add(app: &TestApp, admin: &Caller, team: &str, hall: &str, day: u32, hour: u32) {
    let event = json!({
        "kind": "match", "team": team, "title": "A game", "venue": hall,
        "starts_at": format!("2098-08-{day}T{hour}:00"),
        "ends_at": format!("2098-08-{day}T{}:00", hour + 1)
    });
    let added = app.send(admin, "POST", "/events", event).await;
    assert_eq!(added.status, 201, "{}", added.body);
}

/// The teams of the games listed at `path`.
async fn listed(app: &TestApp, caller: &Caller, path: &str) -> Vec<String> {
    let answer = app.get(caller, path).await;
    assert_eq!(answer.status, 200, "{}", answer.body);
    let games = answer.body["games"].as_array().expect("games");
    games
        .iter()
        .map(|game| game["team"].as_str().expect("team").to_string())
        .collect()
}

/// Each marked game: its team and who each clash is for.
async fn marked(app: &TestApp, caller: &Caller, path: &str) -> Vec<Value> {
    let answer = app.get(caller, path).await;
    assert_eq!(answer.status, 200, "{}", answer.body);
    let games = answer.body["games"].as_array().expect("games");
    games
        .iter()
        .map(|game| {
            let clashes = game["clashes"].as_array().expect("clashes");
            let coaches: Vec<_> = clashes.iter().map(|clash| &clash["coaches"]).collect();
            json!([game["team"], coaches])
        })
        .collect()
}

#[test]
fn the_coaches_to_pick_are_told_with_their_teams_to_a_logged_in_reader_only() {
    run(async {
        let (app, admin, visitor) = schedule().await;
        let told = app.get(&admin, "/games/coaches").await.body;
        assert_eq!(
            told,
            json!({ "coaches": [
                { "name": "Ann Sten", "teams": ["P7"] },
                { "name": "Bo Ek", "teams": ["F11", "P9"] },
                { "name": "Kim Berg", "teams": ["F11", "P12"] },
            ] })
        );
        let visitor = app.get(&visitor, "/games/coaches").await.body;
        assert_eq!(visitor, json!({ "coaches": [] }));
    });
}

#[test]
fn people_who_share_a_name_without_one_user_are_told_apart_by_their_teams() {
    run(async {
        let teams = vec![team(1, "P12", &["Kim Berg"]), team(2, "F11", &["Kim Berg"])];
        let app = with_teams(teams).await;
        let admin = app.admin().await;
        for team in ["P12", "F11"] {
            add(&app, &admin, team, "North Hall", 10, 10).await;
        }
        let told = app.get(&admin, "/games/coaches").await.body;
        assert_eq!(
            told,
            json!({ "coaches": [
                { "name": "Kim Berg (F11)", "teams": ["F11"] },
                { "name": "Kim Berg (P12)", "teams": ["P12"] },
            ] })
        );
        let games = listed(&app, &admin, "/games?coach=Kim%20Berg%20(F11)").await;
        assert_eq!(games, ["F11"]);
    });
}

#[test]
fn a_linked_user_is_offered_under_their_user_name_whatever_the_coach_rows_are_called() {
    run(async {
        let mut teams = vec![team(1, "F12", &["E. Coach"]), team(2, "P14", &["Coach E"])];
        for team in &mut teams {
            team.coaches[0].user = Some(5);
        }
        let app = with_teams(teams).await;
        let admin = app.admin().await;
        accounts(&app, &[(5, "Example Coach")]).await;
        for team in ["F12", "P14"] {
            add(&app, &admin, team, "North Hall", 10, 10).await;
        }
        let told = app.get(&admin, "/games/coaches").await.body;
        assert_eq!(
            told,
            json!({ "coaches": [{ "name": "Example Coach", "teams": ["F12", "P14"] }] })
        );
    });
}

#[test]
fn names_that_differ_only_in_case_or_spaces_have_their_teams_after_them() {
    run(async {
        let teams = vec![
            team(1, "P12", &["Kim Berg"]),
            team(2, "F11", &["kim berg"]),
            team(3, "P9", &["KimBerg"]),
        ];
        let app = with_teams(teams).await;
        let admin = app.admin().await;
        for team in ["P12", "F11", "P9"] {
            add(&app, &admin, team, "North Hall", 10, 10).await;
        }
        let told = app.get(&admin, "/games/coaches").await.body;
        assert_eq!(
            told,
            json!({ "coaches": [
                { "name": "Kim Berg (P12)", "teams": ["P12"] },
                { "name": "KimBerg (P9)", "teams": ["P9"] },
                { "name": "kim berg (F11)", "teams": ["F11"] },
            ] })
        );
    });
}

#[test]
fn a_picked_coach_lists_the_games_of_their_teams_with_the_marks_of_that_coach() {
    run(async {
        let (app, admin, _) = schedule().await;
        let games = listed(&app, &admin, "/games?coach=Kim%20Berg").await;
        assert_eq!(games, ["F11", "P12"]);
        let marks = marked(&app, &admin, "/games/clashes?coach=Kim%20Berg").await;
        assert_eq!(
            marks,
            [
                json!(["F11", [["Kim Berg"]]]),
                json!(["P12", [["Kim Berg"]]])
            ]
        );
    });
}

#[test]
fn a_picked_team_is_checked_beside_the_picked_coaches() {
    run(async {
        let (app, admin, _) = schedule().await;
        // Kim's teams, and P9, whose coach Bo is then checked too
        let picked = "coach=Kim%20Berg&team=P9";
        let games = listed(&app, &admin, &format!("/games?{picked}")).await;
        assert_eq!(games, ["F11", "P12", "P9"]);
        let marks = marked(&app, &admin, &format!("/games/clashes?{picked}")).await;
        assert_eq!(
            marks,
            [
                json!(["F11", [["Kim Berg"], ["Bo Ek"]]]),
                json!(["P12", [["Kim Berg"]]]),
                json!(["P9", [["Bo Ek"]]])
            ]
        );
    });
}

#[test]
fn a_coach_without_a_user_or_one_that_is_gone_lists_no_other_games() {
    run(async {
        let (app, admin, _) = schedule().await;
        let ann = listed(&app, &admin, "/games?coach=Ann%20Sten").await;
        let gone = listed(&app, &admin, "/games?coach=Nobody").await;
        assert_eq!((ann, gone), (vec!["P7".to_string()], vec![]));
    });
}

#[test]
fn a_coach_pick_is_passed_over_for_a_visitor() {
    run(async {
        let (app, _, visitor) = schedule().await;
        let games = listed(&app, &visitor, "/games?coach=Kim%20Berg").await;
        assert_eq!(games, ["F11", "P12", "P9", "P7"]);
        let marks = marked(&app, &visitor, "/games/clashes?coach=Kim%20Berg").await;
        assert_eq!(marks.len(), 3);
    });
}

/// Kim coaches P12 and F11, and Bo P9. On the 10th Kim's teams play apart in
/// two halls, on the 11th at once in one hall, and on the 12th P9 plays alone.
async fn weekend() -> (TestApp, Caller, Caller) {
    let mut teams = vec![
        team(1, "P12", &["Kim Berg"]),
        team(2, "F11", &["Kim Berg"]),
        team(3, "P9", &["Bo Ek"]),
    ];
    for (team, user) in [(0, 5), (1, 5), (2, 6)] {
        teams[team].coaches[0].user = Some(user);
    }
    let app = with_teams(teams).await;
    let admin = app.admin().await;
    accounts(&app, &[(5, "Kim Berg"), (6, "Bo Ek")]).await;
    for (team, hall, day, hour) in [
        ("P12", "North Hall", 10, 10),
        ("F11", "South Hall", 10, 16),
        ("P12", "North Hall", 11, 10),
        ("F11", "north hall", 11, 10),
        ("P9", "West Hall", 12, 10),
    ] {
        add(&app, &admin, team, hall, day, hour).await;
    }
    app.grant_to_public("games").await;
    let visitor = app.anonymous();
    (app, admin, visitor)
}

/// Each game listed at `path`: its team and day.
async fn days(app: &TestApp, caller: &Caller, path: &str) -> Vec<String> {
    let answer = app.get(caller, path).await;
    assert_eq!(answer.status, 200, "{}", answer.body);
    let games = answer.body["games"].as_array().expect("games");
    games
        .iter()
        .map(|game| {
            let team = game["team"].as_str().expect("team");
            let day = &game["starts_at"].as_str().expect("start")[8..10];
            format!("{team} {day}")
        })
        .collect()
}

#[test]
fn the_ticked_boxes_list_the_games_that_match_any_of_them() {
    run(async {
        let (app, _, visitor) = weekend().await;
        for (ticked, expected) in [
            ("clashes=true", vec!["F11 11", "P12 11"]),
            ("other_halls=true", vec!["P12 10", "F11 10"]),
            (
                "clashes=true&other_halls=true",
                vec!["P12 10", "F11 10", "F11 11", "P12 11"],
            ),
            (
                "clashes=false",
                vec!["P12 10", "F11 10", "F11 11", "P12 11", "P9 12"],
            ),
        ] {
            let games = days(&app, &visitor, &format!("/games?{ticked}")).await;
            assert_eq!(games, expected, "{ticked}");
        }
    });
}

#[test]
fn a_ticked_box_goes_by_what_is_picked() {
    run(async {
        let (app, admin, _) = weekend().await;
        let bo = days(&app, &admin, "/games?coach=Bo%20Ek&other_halls=true").await;
        let f11 = days(&app, &admin, "/games?team=F11&other_halls=true").await;
        assert_eq!((bo, f11), (vec![], vec!["F11 10".to_string()]));
    });
}

#[test]
fn a_box_that_is_neither_true_nor_false_is_refused() {
    run(async {
        let (app, admin, _) = weekend().await;
        let mut refused = Vec::new();
        for ticked in ["clashes=1", "other_halls=yes"] {
            let answer = app.get(&admin, &format!("/games?{ticked}")).await;
            refused.push((answer.status, answer.body["reason"].clone()));
        }
        assert_eq!(
            refused,
            [
                (400, json!("clashes_invalid")),
                (400, json!("other_halls_invalid"))
            ]
        );
    });
}

#[test]
fn the_games_and_those_with_a_clash_are_counted_for_what_is_picked() {
    run(async {
        let (app, admin, _) = weekend().await;
        let mut counted = Vec::new();
        for picked in [
            "",
            "?coach=Bo%20Ek",
            "?team=F11",
            "?season=VT-98",
            "?clashes=true&other_halls=true",
        ] {
            let answer = app.get(&admin, &format!("/games/clashes{picked}")).await;
            assert_eq!(answer.status, 200, "{}", answer.body);
            counted.push(answer.body["count"].clone());
        }
        let of = |games, clashing| json!({ "games": games, "clashing": clashing });
        // The boxes narrow the list, not what is counted
        assert_eq!(counted, [of(5, 2), of(1, 0), of(2, 1), of(0, 0), of(5, 2)]);
    });
}

#[test]
fn a_name_that_was_told_is_picked_also_with_a_namesake_on_a_team_without_games() {
    run(async {
        let teams = vec![team(1, "P12", &["Kim Berg"]), team(2, "F11", &["Kim Berg"])];
        let app = with_teams(teams).await;
        let admin = app.admin().await;
        add(&app, &admin, "P12", "North Hall", 10, 10).await;
        let practice = json!({
            "kind": "practice", "team": "F11", "title": "Practice",
            "starts_at": "2098-08-11T10:00", "ends_at": "2098-08-11T11:00"
        });
        let added = app.send(&admin, "POST", "/events", practice).await;
        assert_eq!(added.status, 201, "{}", added.body);
        let told = app.get(&admin, "/games/coaches").await.body;
        let games = listed(&app, &admin, "/games?coach=Kim%20Berg").await;
        assert_eq!(
            (told, games),
            (
                json!({ "coaches": [{ "name": "Kim Berg", "teams": ["P12"] }] }),
                vec!["P12".to_string()]
            )
        );
    });
}
