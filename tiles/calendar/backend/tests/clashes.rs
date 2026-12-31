//! The clashes of the game schedule, through the real router.

mod common;

use common::{accounts, team, with_teams};
use skali_module_api::serde_json::Value;
use skali_testing::{json, run, Caller, TestApp};

/// The calendar where Kim, one user, coaches P12 and F11, and both play at the
/// same time in two halls. Its admin, and a visitor who is given the game
/// schedule.
async fn schedule() -> (TestApp, Caller, Caller) {
    let mut teams = vec![
        team(1, "P-12", &["Kim Berg"]),
        team(2, "F11", &["Kim Berg", "Bo Berg"]),
    ];
    for team in &mut teams {
        team.coaches[0].user = Some(5);
    }
    let app = with_teams(teams).await;
    let admin = app.admin().await;
    accounts(&app, &[(5, "Kim Berg")]).await;
    for (team, hall) in [("P12", "North Hall"), ("F11", "South Hall")] {
        let event = json!({
            "kind": "match", "team": team, "title": "A game", "venue": hall,
            "starts_at": "2098-08-10T10:00", "ends_at": "2098-08-10T11:00"
        });
        let added = app.send(&admin, "POST", "/events", event).await;
        assert_eq!(added.status, 201, "{}", added.body);
    }
    app.grant_to_public("games").await;
    let visitor = app.anonymous();
    (app, admin, visitor)
}

/// Each marked game: its team, its mark and who each clash is for.
fn marked(body: &Value) -> Vec<Value> {
    let games = body["games"].as_array().expect("games");
    games
        .iter()
        .map(|game| {
            let clashes: Vec<_> = game["clashes"]
                .as_array()
                .expect("clashes")
                .iter()
                .map(|clash| clash["coaches"].clone())
                .collect();
            json!([game["team"], game["clash"], clashes])
        })
        .collect()
}

#[test]
fn a_visitor_reads_which_games_clash_and_no_coach_name() {
    run(async {
        let (app, _, visitor) = schedule().await;
        let answer = app.get(&visitor, "/games/clashes").await;
        assert_eq!(
            (answer.status, marked(&answer.body), &answer.body["coaches"]),
            (
                200,
                vec![json!(["F11", "clash", [[]]]), json!(["P12", "clash", [[]]])],
                &json!({})
            )
        );
        assert!(!answer.body.to_string().contains("Berg"));
    });
}

#[test]
fn a_logged_in_reader_is_told_each_teams_coaches_and_who_a_clash_is_for() {
    run(async {
        let (app, admin, _) = schedule().await;
        let answer = app.get(&admin, "/games/clashes").await;
        assert_eq!(
            (marked(&answer.body), &answer.body["coaches"]),
            (
                vec![
                    json!(["F11", "clash", [["Kim Berg"]]]),
                    json!(["P12", "clash", [["Kim Berg"]]])
                ],
                &json!({ "F11": ["Kim Berg", "Bo Berg"], "P12": ["Kim Berg"] })
            )
        );
    });
}
