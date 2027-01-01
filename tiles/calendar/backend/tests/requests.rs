//! Asking for a new time, through the real router.

mod common;

use common::{team, with_teams};
use skali_module_api::serde_json::Value;
use skali_testing::{json, run, Caller, TestApp};

const COACH: &str = "coach@club.example";
/// The id of the user made after the admin.
const COACH_ID: i64 = 3;

/// The calendar with a game of F11 and one of P12, both on 10 August 2098. The
/// coach of F11 is the user `coach`. Its admin and the coach.
async fn club() -> (TestApp, Caller, Caller) {
    let mut f11 = team(1, "F11", &["Kim Berg"]);
    f11.coaches[0].user = Some(COACH_ID);
    let app = with_teams(vec![f11, team(2, "P12", &["Bo Berg"])]).await;
    let admin = app.admin().await;
    let coach = app.user(COACH).await;
    app.grant_to_user("games", COACH).await;
    assert_eq!(app.user_id(COACH).await, COACH_ID);
    for (team, hour) in [("F11", "10"), ("P12", "15")] {
        add(&app, &admin, team, hour, "North Hall").await;
    }
    (app, admin, coach)
}

async fn add(app: &TestApp, admin: &Caller, team: &str, hour: &str, venue: &str) {
    let event = json!({
        "kind": "match", "team": team, "title": "A game", "venue": venue,
        "starts_at": format!("2098-08-10T{hour}:00"),
        "ends_at": format!("2098-08-10T{hour}:50")
    });
    let added = app.send(admin, "POST", "/events", event).await;
    assert_eq!(added.status, 201, "{}", added.body);
}

fn draft() -> Value {
    json!({
        "suggestions": [
            { "date": "2098-09-01", "from": "10:00", "to": "14:00" },
            { "date": "2098-09-02" }
        ],
        "comment": "The hall is taken"
    })
}

/// The status of each way to ask: reading, checking and saving a draft of the
/// game.
async fn asking(app: &TestApp, caller: &Caller, game: i64) -> [u16; 3] {
    let check = json!({ "game": game, "suggestions": draft()["suggestions"] });
    let path = format!("/games/requests/drafts/{game}");
    [
        app.get(caller, "/games/requests").await.status,
        app.send(caller, "POST", "/games/requests/check", check)
            .await
            .status,
        app.send(caller, "PUT", &path, draft()).await.status,
    ]
}

#[test]
fn a_visitor_cannot_ask_for_a_new_time() {
    run(async {
        let (app, _, _) = club().await;
        app.grant_to_public("games").await;
        assert_eq!(asking(&app, &app.anonymous(), 1).await, [401, 401, 401]);
    });
}

#[test]
fn only_a_coach_of_the_games_team_or_an_admin_may_ask() {
    run(async {
        let (app, admin, coach) = club().await;
        // The coach of F11 is none of P12's
        assert_eq!(
            (
                asking(&app, &coach, 2).await,
                asking(&app, &coach, 1).await,
                asking(&app, &admin, 2).await
            ),
            ([200, 403, 403], [200, 200, 204], [200, 200, 204])
        );
    });
}

/// Each draft: the team of its game, its suggestions and its comment.
async fn drafts(app: &TestApp, caller: &Caller) -> Vec<Value> {
    let answer = app.get(caller, "/games/requests").await;
    let drafts = answer.body["drafts"].as_array().expect("drafts");
    drafts
        .iter()
        .map(|draft| {
            json!([
                draft["game"]["team"],
                draft["suggestions"],
                draft["comment"]
            ])
        })
        .collect()
}

#[test]
fn a_coachs_suggestions_are_kept_as_a_draft_and_nothing_is_sent() {
    run(async {
        let (app, admin, coach) = club().await;
        let path = "/games/requests/drafts/1";
        app.send(&coach, "PUT", path, draft()).await;
        // Saved again, it takes the place of the one before
        app.send(&coach, "PUT", path, draft()).await;
        let mine = app.get(&coach, "/games/requests").await.body;
        assert_eq!(
            (
                drafts(&app, &coach).await,
                &mine["teams"],
                &mine["any"],
                drafts(&app, &admin).await,
                app.outbox().len()
            ),
            (
                vec![json!(["F11", draft()["suggestions"], "The hall is taken"])],
                &json!(["F11"]),
                &json!(false),
                vec![],
                0
            )
        );
    });
}

#[test]
fn a_draft_has_one_to_three_suggestions_each_with_a_possible_window() {
    run(async {
        let (app, _, coach) = club().await;
        let day = json!({ "date": "2098-09-01" });
        let mut answers = Vec::new();
        for suggestions in [
            json!([]),
            json!([day, day, day, day]),
            json!([{ "date": "2098-09-01", "to": "14:00" }]),
            json!([{ "date": "2098-09-01", "from": "14:00", "to": "14:00" }]),
            json!([{ "date": "2001-09-01" }]),
        ] {
            let body = json!({ "suggestions": suggestions, "comment": "" });
            let answer = app
                .send(&coach, "PUT", "/games/requests/drafts/1", body)
                .await;
            answers.push(answer.body["reason"].clone());
        }
        assert_eq!(
            answers,
            [
                "suggestions_invalid",
                "suggestions_invalid",
                "window_invalid",
                "window_invalid",
                "date_past"
            ]
        );
    });
}

#[test]
fn only_a_coming_match_of_a_team_can_be_moved() {
    run(async {
        let (app, admin, _) = club().await;
        let past = json!({
            "kind": "match", "team": "F11", "title": "A game",
            "starts_at": "2001-08-10T10:00", "ends_at": "2001-08-10T11:00"
        });
        app.send(&admin, "POST", "/events", past).await;
        assert_eq!(
            (
                asking(&app, &admin, 3).await,
                asking(&app, &admin, 99).await
            ),
            ([200, 400, 400], [200, 404, 404])
        );
    });
}

#[test]
fn a_suggestion_is_checked_and_the_games_that_fill_it_are_named() {
    run(async {
        let (app, admin, coach) = club().await;
        // F11 has another game on 10 August, in another hall
        add(&app, &admin, "F11", "18", "South Hall").await;
        let body = json!({ "game": 1, "suggestions": [
            { "date": "2098-09-01", "from": "10:00", "to": "14:00" },
            { "date": "2098-08-10", "from": "12:00", "to": "14:00" }
        ]});
        let answer = app
            .send(&coach, "POST", "/games/requests/check", body)
            .await;
        let verdicts: Vec<Value> = answer.body["verdicts"]
            .as_array()
            .expect("verdicts")
            .iter()
            .map(|verdict| {
                let games = verdict["games"].as_array().expect("games");
                let teams: Vec<_> = games.iter().map(|game| game["team"].clone()).collect();
                json!([verdict["colour"], teams])
            })
            .collect();
        assert_eq!(verdicts, [json!(["green", []]), json!(["red", ["F11"]])]);
    });
}

#[test]
fn deleting_an_account_deletes_its_requests() {
    run(async {
        let (app, _, coach) = club().await;
        app.send(&coach, "PUT", "/games/requests/drafts/1", draft())
            .await;
        let deleted = app.delete_user(COACH_ID).await;
        // The table itself: there is no one left to ask for them
        let kept: i64 =
            skali_module_api::sqlx::query_scalar("SELECT count(*) FROM calendar.request")
                .fetch_one(app.db())
                .await
                .unwrap();
        assert_eq!((deleted, kept), (Ok(()), 0));
    });
}

/// The id of the caller's first draft.
async fn first_draft(app: &TestApp, caller: &Caller) -> i64 {
    let answer = app.get(caller, "/games/requests").await;
    answer.body["drafts"][0]["id"].as_i64().expect("a draft")
}

/// The status and reason of removing the draft with that id.
async fn remove(app: &TestApp, caller: &Caller, id: i64) -> (u16, Value) {
    let path = format!("/games/requests/{id}");
    let answer = app.send(caller, "DELETE", &path, Value::Null).await;
    (answer.status, answer.body["reason"].clone())
}

#[test]
fn a_requester_removes_their_own_draft() {
    run(async {
        let (app, _, coach) = club().await;
        app.send(&coach, "PUT", "/games/requests/drafts/1", draft())
            .await;
        let id = first_draft(&app, &coach).await;
        assert_eq!(
            (remove(&app, &coach, id).await, drafts(&app, &coach).await),
            ((204, Value::Null), vec![])
        );
    });
}

#[test]
fn no_one_removes_another_users_draft() {
    run(async {
        let (app, admin, coach) = club().await;
        app.send(&coach, "PUT", "/games/requests/drafts/1", draft())
            .await;
        let id = first_draft(&app, &coach).await;
        assert_eq!(
            (
                remove(&app, &admin, id).await,
                drafts(&app, &coach).await.len()
            ),
            ((404, json!("draft_unknown")), 1)
        );
    });
}

#[test]
fn a_request_that_is_no_longer_a_draft_is_not_removed() {
    run(async {
        let (app, _, coach) = club().await;
        app.send(&coach, "PUT", "/games/requests/drafts/1", draft())
            .await;
        let id = first_draft(&app, &coach).await;
        // Nothing sends a request yet: the table itself
        skali_module_api::sqlx::query("UPDATE calendar.request SET state = 'requested'")
            .execute(app.db())
            .await
            .unwrap();
        assert_eq!(
            remove(&app, &coach, id).await,
            (404, json!("draft_unknown"))
        );
    });
}

#[test]
fn a_visitor_removes_no_draft() {
    run(async {
        let (app, _, coach) = club().await;
        app.grant_to_public("games").await;
        app.send(&coach, "PUT", "/games/requests/drafts/1", draft())
            .await;
        let id = first_draft(&app, &coach).await;
        assert_eq!(remove(&app, &app.anonymous(), id).await.0, 401);
    });
}

#[test]
fn a_cup_fills_the_time_of_a_suggestion_as_a_match_does() {
    run(async {
        let (app, admin, coach) = club().await;
        let event = json!({
            "kind": "cup", "team": "F11", "title": "A cup", "venue": "South Hall",
            "starts_at": "2098-09-01T08:00", "ends_at": "2098-09-01T18:00"
        });
        let added = app.send(&admin, "POST", "/events", event).await;
        assert_eq!(added.status, 201, "{}", added.body);
        let check = json!({ "game": 1, "suggestions": [draft()["suggestions"][0]] });
        let answer = app
            .send(&coach, "POST", "/games/requests/check", check)
            .await;
        let verdict = &answer.body["verdicts"][0];
        assert_eq!(
            (&verdict["colour"], &verdict["games"][0]["title"]),
            (&json!("red"), &json!("A cup"))
        );
    });
}

#[test]
fn a_cup_of_the_same_sides_at_the_same_time_is_no_entry_of_the_match() {
    run(async {
        let (app, admin, coach) = club().await;
        // Only a coach of the cup's team would be one of the match's, were the two one game
        for (kind, team) in [("match", "P12"), ("cup", "F11")] {
            let event = json!({
                "kind": kind, "team": team, "home": "P12", "away": "F11", "venue": "North Hall",
                "starts_at": "2098-08-11T10:00", "ends_at": "2098-08-11T11:00"
            });
            let added = app.send(&admin, "POST", "/events", event).await;
            assert_eq!(added.status, 201, "{}", added.body);
        }
        // The third game of the calendar is the match of P12
        assert_eq!(asking(&app, &coach, 3).await, [200, 403, 403]);
    });
}
