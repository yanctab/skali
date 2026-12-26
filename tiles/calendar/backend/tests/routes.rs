//! The routes of the calendar, through the real router.

mod common;

use common::{app, source, Feed, ADMIN, URL};
use skali_module_api::serde_json::{json, Value};
use skali_testing::{run, Caller, TestApp};

const OFFICE: &str = "office@club.example";

async fn statuses(app: &TestApp, caller: &Caller) -> Vec<u16> {
    let mut statuses = Vec::new();
    for (method, path) in [
        ("GET", "/admin/sources"),
        ("POST", "/admin/sources"),
        ("PUT", "/admin/sources/9"),
        ("DELETE", "/admin/sources/9"),
    ] {
        statuses.push(app.send(caller, method, path, source("x")).await.status);
    }
    statuses
}

#[test]
fn the_sync_tile_gives_the_sync_routes_and_nothing_of_the_settings() {
    run(async {
        let (app, admin) = app().await;
        app.send(&admin, "POST", "/admin/sources", source("club"))
            .await;
        let office = app.user(OFFICE).await;
        let visitor = app.anonymous();
        let before = app.get(&office, "/sync/sources").await.status;
        app.grant_to_user("calendar-sync", OFFICE).await;
        let list = app.get(&office, "/sync/sources").await;
        let one = app.get(&office, "/sync/sources/1").await;
        assert_eq!(
            (before, list.status, one.status),
            (403, 200, 200),
            "the sync tile opens the sync routes"
        );
        assert_eq!(
            (list.body, one.body["source"].clone()),
            (
                json!({
                    "sources": [{ "id": 1, "name": "club", "sync_daily": true }],
                    "is_admin": false
                }),
                json!({
                    "kind": "svenskalag",
                    "team_suffix": "",
                    "cup_words": [],
                    "practice_words": ["träning"],
                    "timezone": "Europe/Stockholm"
                })
            )
        );
        assert_eq!(statuses(&app, &office).await, [403, 403, 403, 403]);
        assert_eq!(statuses(&app, &visitor).await, [401, 401, 401, 401]);
        assert_eq!(app.get(&visitor, "/sync/sources").await.status, 401);
    });
}

#[test]
fn an_admin_adds_changes_and_is_told_why_a_source_is_refused() {
    run(async {
        let (app, admin) = app().await;
        let added = app
            .send(&admin, "POST", "/admin/sources", source("club"))
            .await;
        let changed = json!({
            "name": "main", "sync_daily": false, "kind": "svenskalag", "url": URL,
            "practice_words": []
        });
        let changed = app.send(&admin, "PUT", "/admin/sources/1", changed).await;
        let listed = app.get(&admin, "/admin/sources").await.body;
        assert_eq!(
            (
                added.status,
                added.body["url"].as_str(),
                changed.status,
                &listed["sources"][0]["name"],
                &listed["sources"][0]["sync_daily"],
                &listed["sources"][0]["practice_words"],
            ),
            (
                201,
                Some(URL),
                200,
                &json!("main"),
                &json!(false),
                &json!([])
            )
        );
        app.send(&admin, "POST", "/admin/sources", source("other"))
            .await;
        let mut refused: Vec<(u16, Value)> = Vec::new();
        for (method, path, body) in [
            ("POST", "/admin/sources", source(" ")),
            ("POST", "/admin/sources", source("main")),
            ("PUT", "/admin/sources/2", source("main")),
            ("PUT", "/admin/sources/9", source("new")),
            (
                "POST",
                "/admin/sources",
                json!({ "name": "new", "kind": "svenskalag", "url": "http://club.example/a" }),
            ),
            ("POST", "/admin/sources", json!({ "name": "new" })),
        ] {
            let answer = app.send(&admin, method, path, body).await;
            refused.push((answer.status, answer.body["reason"].clone()));
        }
        assert_eq!(
            refused,
            [
                (400, json!("name_empty")),
                (409, json!("name_taken")),
                (409, json!("name_taken")),
                (404, json!("source_unknown")),
                (400, json!("url_not_https")),
                (400, json!("source_invalid")),
            ]
        );
    });
}

/// How many events and runs the source with that id has.
async fn stored(app: &TestApp, admin: &Caller, id: i64) -> Option<(i64, usize)> {
    let listed = app.get(admin, "/admin/sources").await.body;
    let sources = listed["sources"].as_array().unwrap();
    let source = sources.iter().find(|source| source["id"] == id)?;
    let status = app.get(admin, &format!("/sync/sources/{id}")).await.body;
    Some((
        source["events"].as_i64().unwrap(),
        status["runs"].as_array().unwrap().len(),
    ))
}

#[test]
fn deleting_a_source_removes_its_events_and_runs_and_nothing_of_others() {
    run(async {
        let (app, admin) = app().await;
        let feed = Feed::with(&["a", "b"]);
        for name in ["one", "two"] {
            app.send(&admin, "POST", "/admin/sources", source(name))
                .await;
            app.command(ADMIN, &["sync", name, "--file", feed.path()])
                .await
                .unwrap();
        }
        let deleted = app
            .send(&admin, "DELETE", "/admin/sources/1", json!({}))
            .await;
        let again = app
            .send(&admin, "DELETE", "/admin/sources/1", json!({}))
            .await;
        assert_eq!(
            (
                deleted.status,
                again.status,
                stored(&app, &admin, 1).await,
                stored(&app, &admin, 2).await,
                app.get(&admin, "/sync/sources/1").await.status,
            ),
            (204, 404, None, Some((2, 1)), 404)
        );
    });
}
