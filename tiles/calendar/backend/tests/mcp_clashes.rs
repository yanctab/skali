//! The MCP tool `list_game_clashes`: anonymous through `/mcp`, and logged in
//! as `skali mcp call --as` runs it.

mod common;

use common::{accounts, team, with_teams, ADMIN};
use skali_module_api::serde_json::{self, Value};
use skali_testing::{json, run, Caller, TestApp};

/// The calendar where Kim coaches P12 and F11, and Bo coaches F11 and P9. On
/// the 10th F11 plays while Kim is with P12; on the 11th while Bo is with P9
/// too. Ann has P7, which clashes with nothing. And its admin.
async fn schedule() -> (TestApp, Caller) {
    let mut teams = vec![
        team(1, "P12", &["Kim Berg"]),
        team(2, "F11", &["Kim Berg", "Bo Ek"]),
        team(3, "P9", &["Bo Ek"]),
        team(4, "P7", &["Ann Ask"]),
    ];
    // Each is one person for having one user
    for coach in teams.iter_mut().flat_map(|team| &mut team.coaches) {
        coach.user = Some(match coach.name.as_str() {
            "Kim Berg" => 5,
            "Bo Ek" => 6,
            _ => 7,
        });
    }
    let app = with_teams(teams).await;
    let admin = app.admin().await;
    accounts(&app, &[(5, "Kim Berg"), (6, "Bo Ek"), (7, "Ann Ask")]).await;
    let games = [
        ("F11", 10, "North Hall"),
        ("P12", 10, "South Hall"),
        ("F11", 11, "North Hall"),
        ("P12", 11, "South Hall"),
        ("P9", 11, "West Hall"),
        ("P7", 12, "West Hall"),
    ];
    for (team, day, hall) in games {
        let event = json!({
            "kind": "match", "team": team, "title": "A game", "venue": hall,
            "starts_at": format!("2098-08-{day}T10:00"), "ends_at": format!("2098-08-{day}T11:00")
        });
        let added = app.send(&admin, "POST", "/events", event).await;
        assert_eq!(added.status, 201, "{}", added.body);
    }
    app.mcp_settings(true, true).await;
    app.grant_to_public("games").await;
    (app, admin)
}

/// What a logged-in caller is given.
async fn logged_in(app: &TestApp, arguments: Value) -> Result<Value, String> {
    app.tool_as(ADMIN, "list_game_clashes", arguments).await
}

fn team_and_day(game: &Value) -> String {
    let day = &game["starts_at"].as_str().expect("a start")[8..10];
    format!("{} {day}", game["team"].as_str().expect("a team"))
}

/// Each clash of each marked game, as "game: mark with other game, coaches".
fn marked(answer: &Value) -> Vec<String> {
    let games = answer["games"].as_array().expect("games");
    let mut marked: Vec<String> = games
        .iter()
        .flat_map(|game| {
            let clashes = game["clashes"].as_array().expect("clashes");
            clashes.iter().map(move |clash| {
                let coaches: Vec<&str> = clash["coaches"]
                    .as_array()
                    .expect("coaches")
                    .iter()
                    .filter_map(Value::as_str)
                    .collect();
                format!(
                    "{}: {} with {}, {}",
                    team_and_day(game),
                    clash["mark"].as_str().expect("a mark"),
                    team_and_day(&clash["with"]),
                    coaches.join(" and ")
                )
            })
        })
        .collect();
    marked.sort();
    marked
}

#[test]
fn without_arguments_it_gives_every_coachs_clashes_with_the_coach_and_the_other_game() {
    run(async {
        let (app, _) = schedule().await;
        let answer = logged_in(&app, json!({})).await.unwrap();
        assert_eq!(
            marked(&answer),
            [
                "F11 10: clash with P12 10, Kim Berg",
                "F11 11: clash with P12 11, Kim Berg",
                "F11 11: clash with P9 11, Bo Ek",
                "P12 10: clash with F11 10, Kim Berg",
                "P12 11: clash with F11 11, Kim Berg",
                "P9 11: clash with F11 11, Bo Ek",
            ]
        );
    });
}

/// What an anonymous caller of `/mcp` is given, or the words it is refused
/// with.
async fn anonymous(app: &TestApp, arguments: Value) -> Result<Value, String> {
    let params = json!({ "name": "list_game_clashes", "arguments": arguments });
    let result = app.mcp("tools/call", params).await.body["result"].clone();
    let text = result["content"][0]["text"]
        .as_str()
        .unwrap_or_else(|| panic!("no result: {result}"));
    match result["isError"].as_bool() {
        Some(true) => Err(text.to_string()),
        _ => Ok(serde_json::from_str(text).unwrap()),
    }
}

#[test]
fn an_anonymous_caller_is_given_the_marks_without_coach_names() {
    run(async {
        let (app, _) = schedule().await;
        let answer = anonymous(&app, json!({})).await.unwrap();
        assert_eq!(
            marked(&answer),
            [
                "F11 10: clash with P12 10, ",
                "F11 11: clash with P12 11, ",
                "F11 11: clash with P9 11, ",
                "P12 10: clash with F11 10, ",
                "P12 11: clash with F11 11, ",
                "P9 11: clash with F11 11, ",
            ]
        );
        // Nowhere in the answer, the other game in `with` included
        let text = answer.to_string();
        assert!(
            !text.contains("Kim Berg") && !text.contains("Bo Ek"),
            "{text}"
        );
    });
}

#[test]
fn coaches_narrow_as_the_page_does() {
    run(async {
        let (app, _) = schedule().await;
        let answer = logged_in(&app, json!({ "coaches": ["Bo Ek"] }))
            .await
            .unwrap();
        assert_eq!(
            marked(&answer),
            [
                "F11 11: clash with P9 11, Bo Ek",
                "P9 11: clash with F11 11, Bo Ek"
            ]
        );
    });
}

#[test]
fn coaches_are_found_whatever_the_case_of_their_names() {
    run(async {
        let (app, _) = schedule().await;
        let answer = logged_in(&app, json!({ "coaches": ["bo EK"] }))
            .await
            .unwrap();
        assert_eq!(
            marked(&answer),
            [
                "F11 11: clash with P9 11, Bo Ek",
                "P9 11: clash with F11 11, Bo Ek"
            ]
        );
    });
}

#[test]
fn the_coach_named_first_is_suggested_first_whatever_the_case() {
    run(async {
        let (app, _) = schedule().await;
        let exact = json!({ "coaches": ["Kim Berg", "Bo Ek"], "group": true });
        let other = json!({ "coaches": ["kim berg", "BO EK"], "group": true });
        let exact = logged_in(&app, exact).await.unwrap();
        assert_eq!(logged_in(&app, other).await.unwrap(), exact);
    });
}

#[test]
fn teams_narrow_as_the_page_does() {
    run(async {
        let (app, _) = schedule().await;
        let answer = anonymous(&app, json!({ "teams": ["p12"] })).await.unwrap();
        assert_eq!(
            marked(&answer),
            ["P12 10: clash with F11 10, ", "P12 11: clash with F11 11, "]
        );
    });
}

#[test]
fn from_and_to_narrow_the_games_that_are_listed() {
    run(async {
        let (app, _) = schedule().await;
        let days = json!({ "from": "2098-08-10", "to": "2098-08-10" });
        let answer = anonymous(&app, days).await.unwrap();
        assert_eq!(
            marked(&answer),
            ["F11 10: clash with P12 10, ", "P12 10: clash with F11 10, "]
        );
    });
}

#[test]
fn an_anonymous_caller_is_refused_coaches_and_group_with_the_reason() {
    run(async {
        let (app, _) = schedule().await;
        let reason = "coaches and group are only for a logged-in caller, as coach names are \
                      given to no one else";
        let mut refused = Vec::new();
        for arguments in [json!({ "coaches": ["Bo Ek"] }), json!({ "group": true })] {
            refused.push(anonymous(&app, arguments).await);
        }
        assert_eq!(refused, [Err(reason.to_string()), Err(reason.to_string())]);
    });
}

#[test]
fn group_gives_the_suggested_coach_and_the_games_without_one() {
    run(async {
        let (app, _) = schedule().await;
        let arguments = json!({ "coaches": ["Kim Berg", "Bo Ek"], "group": true });
        let answer = logged_in(&app, arguments).await.unwrap();
        let games: Vec<Value> = answer["group"]["games"]
            .as_array()
            .expect("group")
            .iter()
            .map(|game| json!([team_and_day(game), game["suggested"], game["no_coach"]]))
            .collect();
        assert_eq!(
            games,
            [
                json!(["F11 10", "Bo Ek", false]),
                json!(["F11 11", null, true])
            ]
        );
    });
}

#[test]
fn overlapping_games_of_one_team_are_a_clash_and_need_two_coaches() {
    run(async {
        let (app, admin) = schedule().await;
        for (starts, ends) in [("10:00", "11:00"), ("10:30", "11:30")] {
            let event = json!({
                "kind": "match", "team": "F11", "title": "A game", "venue": "North Hall",
                "starts_at": format!("2098-08-14T{starts}"), "ends_at": format!("2098-08-14T{ends}")
            });
            let added = app.send(&admin, "POST", "/events", event).await;
            assert_eq!(added.status, 201, "{}", added.body);
        }
        let arguments = json!({
            "coaches": ["Kim Berg", "Bo Ek"], "group": true, "from": "2098-08-14"
        });
        let answer = logged_in(&app, arguments).await.unwrap();
        let suggested: Vec<&Value> = answer["group"]["games"]
            .as_array()
            .expect("group")
            .iter()
            .map(|game| &game["suggested"])
            .collect();
        assert_eq!(
            (marked(&answer), suggested),
            (
                vec!["F11 14: clash with F11 14, Kim Berg and Bo Ek".to_string(); 2],
                vec![&json!("Kim Berg"), &json!("Bo Ek")]
            )
        );
    });
}

#[test]
fn group_with_fewer_than_two_coaches_is_refused_with_the_reason() {
    run(async {
        let (app, _) = schedule().await;
        let arguments = json!({ "coaches": ["Kim Berg"], "group": true });
        assert_eq!(
            logged_in(&app, arguments).await,
            Err("group needs two or more coaches, named in coaches".to_string())
        );
    });
}

#[test]
fn a_logged_in_callers_own_links_are_not_counted() {
    run(async {
        let (app, admin) = schedule().await;
        let without = logged_in(&app, json!({})).await.unwrap();
        // With it the admin's page has Bo busy with P12 too
        let filter = json!({
            "teams": [], "season": "", "kinds": [], "origins": [], "club_events": true,
            "view": "list", "links": [{ "coach": "Bo Ek", "team": "P12" }]
        });
        let saved = app.send(&admin, "PUT", "/games/filter", filter).await;
        assert_eq!(saved.status, 204, "{}", saved.body);
        let with = logged_in(&app, json!({})).await.unwrap();
        assert_eq!(marked(&with), marked(&without));
    });
}

#[test]
fn a_request_for_a_new_time_and_its_comment_are_not_in_the_answer() {
    run(async {
        let (app, admin) = schedule().await;
        let without = logged_in(&app, json!({})).await.unwrap();
        let draft = json!({
            "suggestions": [{ "date": "2098-09-01" }],
            "comment": "The hall is taken"
        });
        let saved = app
            .send(&admin, "PUT", "/games/requests/drafts/1", draft)
            .await;
        assert_eq!(saved.status, 204, "{}", saved.body);
        assert_eq!(logged_in(&app, json!({})).await.unwrap(), without);
    });
}
