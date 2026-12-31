//! A linked coach is named by their user name on the game schedule, whatever
//! their coach rows are called.

mod common;

use common::{accounts, team, with_teams};
use skali_module_api::serde_json::Value;
use skali_testing::{json, run, Caller, TestApp};

/// The calendar where one user, Example Coach, is "E. Coach" of P14 and
/// "Coach E." of F11, and both play at the same time in two halls. Its admin.
async fn schedule() -> (TestApp, Caller) {
    let mut teams = vec![team(1, "P14", &["E. Coach"]), team(2, "F11", &["Coach E."])];
    for team in &mut teams {
        team.coaches[0].user = Some(5);
    }
    let app = with_teams(teams).await;
    let admin = app.admin().await;
    accounts(&app, &[(5, "Example Coach")]).await;
    for (team, hall) in [("P14", "North Hall"), ("F11", "South Hall")] {
        let event = json!({
            "kind": "match", "team": team, "title": "A game", "venue": hall,
            "starts_at": "2098-08-10T10:00", "ends_at": "2098-08-10T11:00"
        });
        let added = app.send(&admin, "POST", "/events", event).await;
        assert_eq!(added.status, 201, "{}", added.body);
    }
    (app, admin)
}

#[test]
fn a_games_details_name_a_linked_coach_by_their_user_name() {
    run(async {
        let (app, admin) = schedule().await;
        let answer = app.get(&admin, "/games/clashes").await;
        // What the details of a game list as its coaches
        assert_eq!(
            answer.body["coaches"],
            json!({ "F11": ["Example Coach"], "P14": ["Example Coach"] })
        );
    });
}

#[test]
fn a_clash_names_a_linked_coach_by_their_user_name() {
    run(async {
        let (app, admin) = schedule().await;
        let answer = app.get(&admin, "/games/clashes").await;
        let games = answer.body["games"].as_array().expect("games");
        let shared: Vec<&Value> = games
            .iter()
            .map(|game| &game["clashes"][0]["coaches"])
            .collect();
        assert_eq!(
            shared,
            [&json!(["Example Coach"]), &json!(["Example Coach"])]
        );
    });
}

#[test]
fn a_coach_whom_a_team_has_in_two_rows_is_named_once() {
    run(async {
        let mut p14 = team(1, "P14", &["E. Coach", "Example"]);
        for coach in &mut p14.coaches {
            coach.user = Some(5);
        }
        let app = with_teams(vec![p14]).await;
        let admin = app.admin().await;
        accounts(&app, &[(5, "Example Coach")]).await;
        let event = json!({
            "kind": "match", "team": "P14", "title": "A game",
            "starts_at": "2098-08-10T10:00", "ends_at": "2098-08-10T11:00"
        });
        let added = app.send(&admin, "POST", "/events", event).await;
        assert_eq!(added.status, 201, "{}", added.body);
        let answer = app.get(&admin, "/games/clashes").await;
        assert_eq!(answer.body["coaches"], json!({ "P14": ["Example Coach"] }));
    });
}
