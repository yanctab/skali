//! The greeting routes, called through skali's real router.

use skali_module_api::serde_json::Value;
use skali_testing::{json, run, Answer, TestApp};

const BOB: &str = "bob@club.example";
const GREETING: &str = "/greeting";

/// The app with bob, who was granted the `hello` tile through a group.
async fn app_with_bob() -> (TestApp, skali_testing::Caller) {
    let app = TestApp::new(tile_hello::module()).await;
    let bob = app.user(BOB).await;
    app.join(BOB, "members").await;
    app.grant_to_group("hello", "members").await;
    (app, bob)
}

fn refused(answer: Answer) -> (u16, Value) {
    (answer.status, answer.body["reason"].clone())
}

#[test]
fn a_user_granted_hello_reads_the_greeting() {
    run(async {
        let (app, bob) = app_with_bob().await;
        let answer = app.get(&bob, GREETING).await;
        assert_eq!(
            (answer.status, answer.body),
            (200, json!({ "text": "Hello" }))
        );
    });
}

#[test]
fn reading_is_refused_without_the_tile_and_needs_login_for_a_visitor() {
    run(async {
        let app = TestApp::new(tile_hello::module()).await;
        let cy = app.user("cy@club.example").await;
        let as_cy = refused(app.get(&cy, GREETING).await);
        let as_visitor = refused(app.get(&app.anonymous(), GREETING).await);
        assert_eq!(
            (as_cy, as_visitor),
            ((403, json!("forbidden")), (401, json!("login_required")))
        );
    });
}

#[test]
fn a_visitor_reads_the_greeting_once_hello_is_granted_to_the_public() {
    run(async {
        let app = TestApp::new(tile_hello::module()).await;
        app.grant_to_public("hello").await;
        assert_eq!(app.get(&app.anonymous(), GREETING).await.status, 200);
    });
}

#[test]
fn an_admin_changes_the_greeting_and_the_next_read_returns_it() {
    run(async {
        let (app, bob) = app_with_bob().await;
        let admin = app.admin().await;
        let changed = app
            .send(
                &admin,
                "PUT",
                GREETING,
                json!({ "text": "  Welcome to the club  " }),
            )
            .await;
        let read = app.get(&bob, GREETING).await;
        assert_eq!(
            (changed.status, read.body),
            (204, json!({ "text": "Welcome to the club" }))
        );
    });
}

#[test]
fn a_user_who_has_only_hello_may_not_change_the_greeting() {
    run(async {
        let (app, bob) = app_with_bob().await;
        let changed = app
            .send(&bob, "PUT", GREETING, json!({ "text": "Mine now" }))
            .await;
        let read = app.get(&bob, GREETING).await;
        assert_eq!(
            (refused(changed), read.body),
            ((403, json!("forbidden")), json!({ "text": "Hello" }))
        );
    });
}

#[test]
fn an_empty_or_too_long_text_is_refused_with_a_reason() {
    run(async {
        let app = TestApp::new(tile_hello::module()).await;
        let admin = app.admin().await;
        let empty = app
            .send(&admin, "PUT", GREETING, json!({ "text": "   " }))
            .await;
        let long = app
            .send(&admin, "PUT", GREETING, json!({ "text": "x".repeat(201) }))
            .await;
        let longest = app
            .send(&admin, "PUT", GREETING, json!({ "text": "x".repeat(200) }))
            .await;
        assert_eq!(
            (refused(empty), refused(long), longest.status),
            (
                (400, json!("text_empty")),
                (400, json!("text_too_long")),
                204
            )
        );
    });
}

#[test]
fn the_panel_shows_hello_admin_to_admins_only() {
    run(async {
        let (app, bob) = app_with_bob().await;
        let admin = app.admin().await;
        let ids = |answer: Answer| {
            answer.body["sections"]
                .as_array()
                .unwrap()
                .iter()
                .flat_map(|section| section["tiles"].as_array().unwrap())
                .map(|tile| tile["id"].as_str().unwrap().to_string())
                .collect::<Vec<_>>()
        };
        let as_bob = ids(app.panel(&bob).await);
        let as_admin = ids(app.panel(&admin).await);
        assert_eq!(
            (as_bob, as_admin),
            (
                vec!["hello".to_string()],
                vec!["hello".to_string(), "hello-admin".to_string()]
            )
        );
    });
}

#[test]
fn the_admin_page_s_read_is_refused_without_the_admin_tile() {
    run(async {
        let (app, bob) = app_with_bob().await;
        let admin = app.admin().await;
        let as_bob = app.get(&bob, "/admin/greeting").await;
        let as_admin = app.get(&admin, "/admin/greeting").await;
        assert_eq!(
            (refused(as_bob), as_admin.status),
            ((403, json!("forbidden")), 200)
        );
    });
}
