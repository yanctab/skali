//! The Game changes settings: the responsible user and the tight margin.

mod common;

use common::{team, with_teams};
use skali_module_api::serde_json::Value;
use skali_module_api::sqlx;
use skali_testing::{json, run, Caller, TestApp};

const PATH: &str = "/admin/game-changes";
const HANDLER: &str = "handler@club.example";
/// The id of the user made after the admin.
const COACH_ID: i64 = 2;

/// F11 and P12 share their coach, a user. Its admin.
async fn club() -> (TestApp, Caller) {
    let coached = |id, name| {
        let mut team = team(id, name, &["Kim Berg"]);
        team.coaches[0].user = Some(COACH_ID);
        team
    };
    let app = with_teams(vec![coached(1, "F11"), coached(2, "P12")]).await;
    let admin = app.admin().await;
    (app, admin)
}

async fn holder(app: &TestApp, email: &str) -> i64 {
    app.grant_to_user("games-handle", email).await;
    app.user_id(email).await
}

async fn status(app: &TestApp, user: i64, status: &str) {
    sqlx::query("UPDATE skali.users SET status = $2 WHERE id = $1")
        .bind(user)
        .bind(status)
        .execute(app.db())
        .await
        .unwrap();
}

/// The ids of the users who can be picked.
fn offered(body: &Value) -> Vec<i64> {
    let users = body["users"].as_array().expect("users");
    users
        .iter()
        .filter_map(|user| user["id"].as_i64())
        .collect()
}

#[test]
fn until_it_is_set_there_is_no_responsible_user_and_the_margin_is_30_minutes() {
    run(async {
        let (app, admin) = club().await;
        let answer = app.get(&admin, PATH).await.body;
        // The admin is not granted the handler's tile
        assert_eq!(
            answer,
            json!({
                "responsible": null,
                "margin": 30,
                "margin_range": { "lowest": 0, "highest": 120 },
                "users": [],
                "unavailable": null
            })
        );
    });
}

#[test]
fn only_an_invited_or_active_holder_of_the_handlers_tile_can_be_picked() {
    run(async {
        let (app, admin) = club().await;
        app.user("coach@club.example").await;
        let active = holder(&app, HANDLER).await;
        status(&app, active, "active").await;
        let invited = holder(&app, "new@club.example").await;
        let disabled = holder(&app, "old@club.example").await;
        status(&app, disabled, "disabled").await;
        let other = app.user_id("coach@club.example").await;
        let registered = app.register_user("Cy Berg").await;
        sqlx::query(
            "INSERT INTO skali.tile_grants (tile_id, grantee_kind, user_id)
             VALUES ('games-handle', 'user', $1)",
        )
        .bind(registered)
        .execute(app.db())
        .await
        .unwrap();

        let mut listed = offered(&app.get(&admin, PATH).await.body);
        listed.sort();
        let mut refused = Vec::new();
        for user in [disabled, other, registered, 999] {
            let body = json!({ "responsible": user, "margin": 30 });
            let answer = app.send(&admin, "PUT", PATH, body).await;
            refused.push((answer.status, answer.body["reason"].clone()));
        }
        let body = json!({ "responsible": invited, "margin": 45 });
        let saved = app.send(&admin, "PUT", PATH, body).await.status;
        let read = app.get(&admin, PATH).await.body;
        assert_eq!(
            (
                listed,
                refused,
                saved,
                &read["responsible"],
                &read["margin"]
            ),
            (
                vec![active, invited],
                vec![(400, json!("responsible_invalid")); 4],
                204,
                &json!(invited),
                &json!(45)
            )
        );
    });
}

#[test]
fn a_margin_is_0_to_120_minutes() {
    run(async {
        let (app, admin) = club().await;
        let mut answers = Vec::new();
        for margin in [-1, 121, 0, 120] {
            let body = json!({ "responsible": null, "margin": margin });
            let answer = app.send(&admin, "PUT", PATH, body).await;
            answers.push((answer.status, answer.body["reason"].clone()));
        }
        let refused = (400, json!("margin_invalid"));
        let taken = (204, Value::Null);
        assert_eq!(answers, [refused.clone(), refused, taken.clone(), taken]);
    });
}

#[test]
fn a_margin_stored_above_the_widest_is_read_and_used_as_the_widest() {
    run(async {
        let (app, admin) = club().await;
        let body = json!({ "responsible": null, "margin": 30 });
        app.send(&admin, "PUT", PATH, body).await;
        // Set before the range was narrowed to 120
        sqlx::query("UPDATE calendar.game_changes SET margin = 200")
            .execute(app.db())
            .await
            .unwrap();
        assert_eq!(app.get(&admin, PATH).await.body["margin"], json!(120));
    });
}

#[test]
fn only_one_who_configures_the_calendar_reads_or_sets_them() {
    run(async {
        let (app, _) = club().await;
        let user = app.user("coach@club.example").await;
        let body = json!({ "responsible": null, "margin": 0 });
        assert_eq!(
            [
                app.get(&user, PATH).await.status,
                app.send(&user, "PUT", PATH, body).await.status,
            ],
            [403, 403]
        );
    });
}

/// The marks of the games, by the clash rules.
async fn marks(app: &TestApp, admin: &Caller) -> Vec<Value> {
    let answer = app.get(admin, "/games/clashes").await;
    let games = answer.body["games"].as_array().expect("games");
    games.iter().map(|game| game["clash"].clone()).collect()
}

#[test]
fn the_clash_marks_go_by_the_margin_that_is_set() {
    run(async {
        let (app, admin) = club().await;
        // 40 minutes between the end of one and the gathering of the next
        for (team, from, to, venue) in [
            ("F11", "10:00", "11:00", "North Hall"),
            ("P12", "11:40", "12:30", "South Hall"),
        ] {
            let event = json!({
                "kind": "match", "team": team, "title": "A game", "venue": venue,
                "starts_at": format!("2098-08-10T{from}"),
                "ends_at": format!("2098-08-10T{to}")
            });
            app.send(&admin, "POST", "/events", event).await;
        }
        let before = marks(&app, &admin).await;
        let body = json!({ "responsible": null, "margin": 60 });
        app.send(&admin, "PUT", PATH, body).await;
        assert_eq!(
            (before, marks(&app, &admin).await),
            (vec![], vec![json!("tight"), json!("tight")])
        );
    });
}

#[test]
fn deleting_the_responsible_users_account_leaves_none() {
    run(async {
        let (app, admin) = club().await;
        let handler = holder(&app, HANDLER).await;
        let body = json!({ "responsible": handler, "margin": 30 });
        app.send(&admin, "PUT", PATH, body).await;
        assert_eq!(app.delete_user(handler).await, Ok(()));
        assert_eq!(app.get(&admin, PATH).await.body["responsible"], json!(null));
    });
}

/// Makes a holder of the handlers' tile the responsible user.
async fn responsible(app: &TestApp, admin: &Caller) -> i64 {
    let handler = holder(app, HANDLER).await;
    let body = json!({ "responsible": handler, "margin": 30 });
    assert_eq!(app.send(admin, "PUT", PATH, body).await.status, 204);
    handler
}

async fn change(app: &TestApp, statement: &str, user: i64) {
    sqlx::query(statement)
        .bind(user)
        .execute(app.db())
        .await
        .unwrap();
}

#[test]
fn a_responsible_user_who_can_no_longer_get_requests_is_told_with_why() {
    run(async {
        let (app, admin) = club().await;
        let handler = responsible(&app, &admin).await;
        let mut told = vec![app.get(&admin, PATH).await.body["unavailable"].clone()];
        for statement in [
            "DELETE FROM skali.tile_grants WHERE user_id = $1",
            "UPDATE skali.users SET status = 'disabled' WHERE id = $1",
            "UPDATE skali.users SET status = 'registered', email = NULL WHERE id = $1",
        ] {
            change(&app, statement, handler).await;
            let body = app.get(&admin, PATH).await.body;
            assert_eq!(body["responsible"], json!(handler));
            told.push(body["unavailable"]["why"].clone());
        }
        assert_eq!(
            told,
            [
                json!(null),
                json!("no_tile"),
                json!("disabled"),
                json!("no_address")
            ]
        );
    });
}

#[test]
fn saving_with_the_stored_responsible_user_keeps_them_though_they_get_no_requests() {
    run(async {
        let (app, admin) = club().await;
        let handler = responsible(&app, &admin).await;
        status(&app, handler, "disabled").await;
        let body = json!({ "responsible": handler, "margin": 60 });
        let saved = app.send(&admin, "PUT", PATH, body).await.status;
        let read = app.get(&admin, PATH).await.body;
        assert_eq!(
            (saved, &read["responsible"], &read["margin"]),
            (204, &json!(handler), &json!(60))
        );
    });
}

#[test]
fn nobody_or_another_holder_can_replace_one_who_gets_no_requests() {
    run(async {
        let (app, admin) = club().await;
        let old = responsible(&app, &admin).await;
        status(&app, old, "disabled").await;
        let other = holder(&app, "new@club.example").await;
        let mut answers = Vec::new();
        for picked in [json!(other), json!(null), json!(old)] {
            let body = json!({ "responsible": picked, "margin": 30 });
            let status = app.send(&admin, "PUT", PATH, body).await.status;
            let read = app.get(&admin, PATH).await.body;
            answers.push((status, read["responsible"].clone()));
        }
        // Once replaced, they cannot be picked again
        assert_eq!(
            answers,
            [(204, json!(other)), (204, json!(null)), (400, json!(null))]
        );
    });
}
