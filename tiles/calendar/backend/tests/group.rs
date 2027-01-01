//! Group mode of the game schedule, through the real router.

mod common;

use common::{accounts, team, with_teams};
use skali_module_api::serde_json::Value;
use skali_testing::{json, run, Caller, TestApp};

/// The calendar where Kim coaches P12 and F11, and Bo coaches F11 and P9. On
/// the 10th F11 plays while Kim is with P12; on the 11th while Bo is with P9
/// too. And its admin.
async fn schedule() -> (TestApp, Caller) {
    let mut teams = vec![
        team(1, "P12", &["Kim Berg"]),
        team(2, "F11", &["Kim Berg", "Bo Ek"]),
        team(3, "P9", &["Bo Ek"]),
    ];
    // Each is one person for having one user
    for coach in teams.iter_mut().flat_map(|team| &mut team.coaches) {
        coach.user = Some(if coach.name == "Kim Berg" { 5 } else { 6 });
    }
    let app = with_teams(teams).await;
    let admin = app.admin().await;
    accounts(&app, &[(5, "Kim Berg"), (6, "Bo Ek")]).await;
    let games = [
        ("F11", 10, "North Hall"),
        ("P12", 10, "South Hall"),
        ("F11", 11, "North Hall"),
        ("P12", 11, "South Hall"),
        ("P9", 11, "West Hall"),
    ];
    for (team, day, hall) in games {
        let event = json!({
            "kind": "match", "team": team, "title": "A game", "venue": hall,
            "starts_at": format!("2098-08-{day}T10:00"), "ends_at": format!("2098-08-{day}T11:00")
        });
        let added = app.send(&admin, "POST", "/events", event).await;
        assert_eq!(added.status, 201, "{}", added.body);
    }
    (app, admin)
}

const BOTH: &str = "/games/clashes?coach=Kim+Berg&coach=Bo+Ek";

/// Each game that needs a coach: its team, the one suggested and whether there
/// is none.
fn grouped(body: &Value) -> Vec<Value> {
    let games = body["group"]["games"].as_array().expect("group");
    games
        .iter()
        .map(|game| json!([game["team"], game["suggested"], game["no_coach"]]))
        .collect()
}

#[test]
fn two_picked_coaches_are_told_who_takes_each_shared_game() {
    run(async {
        let (app, admin) = schedule().await;
        let answer = app.get(&admin, BOTH).await;
        assert_eq!(
            grouped(&answer.body),
            [json!(["F11", "Bo Ek", false]), json!(["F11", null, true])]
        );
    });
}

#[test]
fn one_picked_coach_has_no_group() {
    run(async {
        let (app, admin) = schedule().await;
        let answer = app.get(&admin, "/games/clashes?coach=Kim+Berg").await;
        assert_eq!(answer.body.get("group"), None);
    });
}

/// The days of the listed games, as `GET /games` answers them.
fn listed(body: &Value) -> Vec<Value> {
    let games = body["games"].as_array().expect("games");
    games
        .iter()
        .map(|game| json!([game["team"], &game["starts_at"].as_str().unwrap()[..10]]))
        .collect()
}

#[test]
fn the_no_coach_box_lists_the_games_without_a_coach_only() {
    run(async {
        let (app, admin) = schedule().await;
        let path = "/games?coach=Kim+Berg&coach=Bo+Ek&no_coach=true";
        let answer = app.get(&admin, path).await;
        assert_eq!(listed(&answer.body), [json!(["F11", "2098-08-11"])]);
    });
}

#[test]
fn a_game_of_a_team_a_picked_coach_has_by_an_own_link_only_is_never_without_a_coach() {
    run(async {
        let (app, admin) = schedule().await;
        // Bo Ek also plays in P12, which makes it a shared team: on the 11th
        // Bo is with P9 and Kim with F11, so nobody is left for P12
        let saved = json!({
            "teams": [], "coaches": [], "season": "", "kinds": [], "origins": [],
            "club_events": true, "view": "list",
            "links": [{ "coach": "Bo Ek", "team": "P12" }],
        });
        let kept = app.send(&admin, "PUT", "/games/filter", saved).await;
        assert_eq!(kept.status, 204, "{}", kept.body);
        let answer = app.get(&admin, BOTH).await;
        let ticked = "/games?coach=Kim+Berg&coach=Bo+Ek&no_coach=true";
        let without = app.get(&admin, ticked).await;
        assert_eq!(
            (grouped(&answer.body).pop(), listed(&without.body)),
            (Some(json!(["P12", null, false])), vec![])
        );
    });
}

/// The calendar where Kim coaches P14 and P14 Blue and Bo those, F12 and
/// Seniors, with these games of the 10th: team, start, end and hall. And its
/// admin.
async fn the_10th(games: &[(&str, &str, &str, &str)]) -> (TestApp, Caller) {
    let mut teams = vec![
        team(1, "P14", &["Kim Berg", "Bo Ek"]),
        team(2, "P14 Blue", &["Kim Berg", "Bo Ek"]),
        team(3, "F12", &["Bo Ek"]),
        team(4, "Seniors", &["Bo Ek"]),
    ];
    for coach in teams.iter_mut().flat_map(|team| &mut team.coaches) {
        coach.user = Some(if coach.name == "Kim Berg" { 5 } else { 6 });
    }
    let app = with_teams(teams).await;
    let admin = app.admin().await;
    accounts(&app, &[(5, "Kim Berg"), (6, "Bo Ek")]).await;
    for (team, from, to, hall) in games {
        let event = json!({
            "kind": "match", "team": team, "title": "A game", "venue": hall,
            "starts_at": format!("2098-08-10T{from}"), "ends_at": format!("2098-08-10T{to}")
        });
        let added = app.send(&admin, "POST", "/events", event).await;
        assert_eq!(added.status, 201, "{}", added.body);
    }
    (app, admin)
}

/// A crowded day: Bo is in two halls with F12 and Seniors, so Kim is given P14
/// Blue in a third and cannot take P14, which starts at `p14`.
async fn crowded_day(p14: &str, until: &str) -> (TestApp, Caller) {
    the_10th(&[
        ("F12", "09:30", "11:30", "North Hall"),
        ("P14 Blue", "10:00", "11:00", "West Hall"),
        ("Seniors", "10:30", "12:30", "South Hall"),
        ("P14", p14, until, "North Hall"),
    ])
    .await
}

/// What keeps the free coaches of `team`'s game from it: each one's name, why,
/// and the team of their game in the way.
fn taken(body: &Value, team: &str) -> Vec<Value> {
    let games = body["group"]["games"].as_array().expect("group");
    let game = games.iter().find(|game| game["team"] == team).expect(team);
    let taken = game["taken"].as_array().expect("taken");
    taken
        .iter()
        .map(|taken| json!([taken["coach"], taken["why"], taken["game"]["team"]]))
        .collect()
}

#[test]
fn a_free_coach_held_back_by_the_hall_limit_is_told_so_with_that_game() {
    run(async {
        let (app, admin) = crowded_day("13:00", "14:00").await;
        let answer = app.get(&admin, BOTH).await;
        assert_eq!(
            taken(&answer.body, "P14"),
            [json!(["Kim Berg", "hall_limit", "P14 Blue"])]
        );
    });
}

#[test]
fn a_free_coach_whose_other_game_overlaps_is_told_the_time_also_on_a_crowded_day() {
    run(async {
        let (app, admin) = crowded_day("10:00", "11:00").await;
        let answer = app.get(&admin, BOTH).await;
        assert_eq!(
            taken(&answer.body, "P14"),
            [json!(["Kim Berg", "time", "P14 Blue"])]
        );
    });
}

#[test]
fn a_free_coach_with_too_little_time_between_two_halls_is_told_it_is_tight() {
    run(async {
        // P14 starts a quarter after P14 Blue ends; F12 holds Bo
        let (app, admin) = the_10th(&[
            ("F12", "10:00", "14:00", "North Hall"),
            ("P14 Blue", "10:00", "11:00", "North Hall"),
            ("P14", "11:15", "12:15", "West Hall"),
        ])
        .await;
        let answer = app.get(&admin, BOTH).await;
        assert_eq!(
            taken(&answer.body, "P14"),
            [json!(["Kim Berg", "tight", "P14 Blue"])]
        );
    });
}

#[test]
fn a_free_coach_given_the_team_in_another_hall_is_told_so() {
    run(async {
        let (app, admin) = the_10th(&[
            ("F12", "09:00", "17:00", "North Hall"),
            ("P14", "10:00", "11:00", "North Hall"),
            ("P14", "15:00", "16:00", "West Hall"),
        ])
        .await;
        let answer = app.get(&admin, BOTH).await;
        let games = answer.body["group"]["games"].as_array().expect("group");
        let second = games.iter().find(|game| game["venue"] == "West Hall");
        let taken = &second.expect("the second game")["taken"][0];
        assert_eq!(
            json!([taken["coach"], taken["why"], taken["game"]["venue"]]),
            json!(["Kim Berg", "team_halls", "North Hall"])
        );
    });
}

#[test]
fn two_cups_of_one_town_that_overlap_need_two_coaches() {
    run(async {
        let (app, admin) = the_10th(&[]).await;
        for team in ["P14", "P14 Blue"] {
            let event = json!({
                "kind": "cup", "team": team, "title": "A cup", "venue": "North Hall, Lake Town",
                "starts_at": "2098-08-10T10:00", "ends_at": "2098-08-10T11:00"
            });
            let added = app.send(&admin, "POST", "/events", event).await;
            assert_eq!(added.status, 201, "{}", added.body);
        }
        let answer = app.get(&admin, BOTH).await;
        assert_eq!(
            grouped(&answer.body),
            [
                json!(["P14", "Kim Berg", false]),
                json!(["P14 Blue", "Bo Ek", false])
            ]
        );
    });
}

#[test]
fn a_game_without_a_venue_takes_no_part_in_group_mode() {
    run(async {
        // F12 is Bo's own: without a venue it does not hold Bo either
        let (app, admin) = the_10th(&[
            ("P14", "10:00", "11:00", ""),
            ("F12", "12:00", "13:00", ""),
            ("P14 Blue", "12:00", "13:00", "North Hall"),
        ])
        .await;
        let answer = app.get(&admin, BOTH).await;
        let games = answer.body["group"]["games"].as_array().expect("group");
        let games: Vec<_> = games
            .iter()
            .map(|game| json!([game["team"], game["free"]]))
            .collect();
        assert_eq!(games, [json!(["P14 Blue", ["Kim Berg", "Bo Ek"]])]);
    });
}
