//! Who may do what in the module, through skali's real router.

use skali_module_api::serde_json::Value;
use skali_testing::{json, run, Caller, TestApp};

/// The tiles of the module the caller may use.
async fn usable(app: &TestApp, caller: &Caller) -> Vec<String> {
    let panel = app.panel(caller).await.body;
    let mut tiles = Vec::new();
    collect(&panel, &mut tiles);
    tiles.sort();
    tiles
}

fn collect(value: &Value, tiles: &mut Vec<String>) {
    match value {
        Value::Array(values) => values.iter().for_each(|value| collect(value, tiles)),
        Value::Object(object) => {
            if object.get("state") == Some(&json!("available")) {
                tiles.push(object["id"].as_str().unwrap().to_string());
            }
            object.values().for_each(|value| collect(value, tiles));
        }
        _ => {}
    }
}

#[test]
fn a_non_admin_is_refused_the_admin_routes() {
    run(async {
        let app = TestApp::new(tile_context::module()).await;
        let bob = app.user("bob@club.example").await;
        let statuses = [
            app.get(&bob, "/admin/source").await.status,
            app.get(&bob, "/admin/source/defaults").await.status,
            app.send(&bob, "PUT", "/admin/source", json!({}))
                .await
                .status,
            app.send(&bob, "POST", "/admin/crawl", json!({ "all": false }))
                .await
                .status,
            app.get(&bob, "/admin/runs").await.status,
            app.get(&bob, "/admin/pages").await.status,
            app.get(&bob, "/admin/pages/1").await.status,
            app.post_file(&bob, "/admin/documents/convert?name=a.md", b"# A".to_vec())
                .await
                .status,
            app.get(&bob, "/admin/documents").await.status,
            app.send(&bob, "POST", "/admin/documents", json!({}))
                .await
                .status,
            app.get(&bob, "/admin/documents/1").await.status,
            app.send(&bob, "PUT", "/admin/documents/1", json!({}))
                .await
                .status,
            app.send(&bob, "DELETE", "/admin/documents/1", json!({}))
                .await
                .status,
        ];
        assert_eq!(statuses, [403; 13]);
    });
}

#[test]
fn the_search_tile_and_the_library_tile_give_nothing_of_each_other() {
    run(async {
        let app = TestApp::new(tile_context::module()).await;
        let searcher = app.user("bob@club.example").await;
        let reader = app.user("cleo@club.example").await;
        app.grant_to_user("context-search", "bob@club.example")
            .await;
        app.grant_to_user("context", "cleo@club.example").await;
        let searching = usable(&app, &searcher).await;
        let reading = usable(&app, &reader).await;
        assert_eq!(searching, ["context-search"]);
        // A tile without a page need not be on the panel; only what else is
        assert!(
            !reading.contains(&"context-search".to_string()),
            "{reading:?}"
        );
        assert!(
            !reading.contains(&"context-admin".to_string()),
            "{reading:?}"
        );
    });
}
