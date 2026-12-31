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
