//! The test support, used the way a tile uses it.

use skali_module_api::axum::http::StatusCode;
use skali_module_api::axum::Json;
use skali_module_api::{Ctx, Migration, Module, Permission, Route, Rule, Tile};
use skali_testing::{json, run, TestApp};

async fn list(ctx: Ctx) -> Json<serde_json::Value> {
    let count: i64 = skali_module_api::sqlx::query_scalar("SELECT count(*) FROM notes.note")
        .fetch_one(ctx.db())
        .await
        .unwrap();
    Json(json!({ "notes": count }))
}

async fn add(ctx: Ctx) -> StatusCode {
    skali_module_api::sqlx::query("INSERT INTO notes.note DEFAULT VALUES")
        .execute(ctx.db())
        .await
        .unwrap();
    StatusCode::NO_CONTENT
}

async fn coach(ctx: Ctx) -> Json<serde_json::Value> {
    let coaches = ctx.actor().user().map_or(0, |user| user.scoped_roles.len());
    Json(json!({ "coaches": coaches }))
}

fn notes() -> Module {
    Module::new("notes")
        .tile(Tile::new("notes").available_with("notes.read"))
        .permissions([
            Permission::new("read", Rule::LoggedIn),
            Permission::new("add", Rule::LoggedIn),
        ])
        .migrations([Migration::new(
            1,
            "create note",
            "CREATE TABLE note (id serial PRIMARY KEY);",
        )])
        .routes([
            Route::get("/list", "read", list),
            Route::post("/list", "add", add),
            Route::get("/coach", "read", coach),
        ])
}

const BOB: &str = "bob@club.example";

#[test]
fn an_admin_gets_the_handlers_answer() {
    run(async {
        let app = TestApp::new(notes()).await;
        let admin = app.admin().await;
        let answer = app.get(&admin, "/list").await;
        assert_eq!((answer.status, answer.body), (200, json!({ "notes": 0 })));
    });
}

#[test]
fn a_user_without_a_grant_is_refused_by_the_real_check() {
    run(async {
        let app = TestApp::new(notes()).await;
        let bob = app.user(BOB).await;
        let as_bob = app.get(&bob, "/list").await;
        let as_visitor = app.get(&app.anonymous(), "/list").await;
        assert_eq!(
            (as_bob.status, as_bob.body, as_visitor.status),
            (403, json!({ "reason": "forbidden" }), 401)
        );
    });
}

#[test]
fn a_user_granted_the_tile_through_a_group_is_answered() {
    run(async {
        let app = TestApp::new(notes()).await;
        let bob = app.user(BOB).await;
        app.join(BOB, "members").await;
        app.grant_to_group("notes", "members").await;
        let added = app.send(&bob, "POST", "/list", json!({})).await;
        let listed = app.get(&bob, "/list").await;
        assert_eq!(
            (added.status, listed.status, listed.body),
            (204, 200, json!({ "notes": 1 }))
        );
    });
}

#[test]
fn a_user_can_be_given_a_scoped_role_and_a_tile_for_all_logged_in() {
    run(async {
        let app = TestApp::new(notes()).await;
        let bob = app.user(BOB).await;
        app.scoped_role(BOB, "coach", "team", "u12-white").await;
        app.grant_to_logged_in("notes").await;
        let answer = app.get(&bob, "/coach").await;
        assert_eq!((answer.status, answer.body), (200, json!({ "coaches": 1 })));
    });
}

#[test]
fn a_turned_off_tile_is_not_found_for_a_user() {
    run(async {
        let app = TestApp::new(notes()).await;
        let bob = app.user(BOB).await;
        app.grant_to_logged_in("notes").await;
        app.turn_off("notes").await;
        assert_eq!(app.get(&bob, "/list").await.status, 404);
    });
}

#[test]
fn each_app_has_a_database_of_its_own() {
    run(async {
        let (one, two) = (TestApp::new(notes()).await, TestApp::new(notes()).await);
        let admin = one.admin().await;
        one.send(&admin, "POST", "/list", json!({})).await;
        let other_admin = two.admin().await;
        let answer = two.get(&other_admin, "/list").await;
        assert_eq!(answer.body, json!({ "notes": 0 }));
    });
}

#[test]
fn a_user_granted_the_tile_directly_is_answered_and_no_one_else() {
    run(async {
        let app = TestApp::new(notes()).await;
        let bob = app.user(BOB).await;
        let cy = app.user("cy@club.example").await;
        app.grant_to_user("notes", BOB).await;
        let as_bob = app.get(&bob, "/list").await;
        let as_cy = app.get(&cy, "/list").await;
        assert_eq!((as_bob.status, as_cy.status), (200, 403));
    });
}
