//! Who may call what of the module, through skali's real router.

use skali_testing::{json, run, Caller, TestApp};

/// The status of every route of the module for `caller`.
async fn statuses(app: &TestApp, caller: &Caller) -> Vec<u16> {
    let season = json!({ "half": "autumn", "year": 2097, "name": "HT-97" });
    let source = json!({ "kind": "svenskalag", "url": "https://calendar.example/feed.ics" });
    let dates = json!({ "dates": [] });
    let sync = json!({ "confirm": false });
    let mut statuses = Vec::new();
    for (method, path, body) in [
        ("GET", "/admin/seasons", None),
        ("GET", "/admin/seasons/defaults?half=spring&year=2098", None),
        ("POST", "/admin/seasons", Some(season)),
        ("PUT", "/admin/seasons/1/source", Some(source)),
        ("PUT", "/admin/seasons/1/dates", Some(dates)),
        ("GET", "/sync/seasons", None),
        ("POST", "/sync/seasons/1", Some(sync)),
        ("GET", "/sync/seasons/1", None),
        ("DELETE", "/admin/seasons/1", None),
    ] {
        let answer = match body {
            Some(body) => app.send(caller, method, path, body).await,
            None if method == "GET" => app.get(caller, path).await,
            None => app.send(caller, method, path, json!(null)).await,
        };
        statuses.push(answer.status);
    }
    statuses
}

#[test]
fn the_game_schedule_is_no_longer_of_the_games_module() {
    run(async {
        let app = TestApp::new(tile_games::module()).await;
        let admin = app.admin().await;
        app.mcp_settings(true, true).await;
        let routes = [
            app.get(&admin, "/games").await.status,
            app.get(&admin, "/seasons").await.status,
        ];
        let tools = app.mcp("tools/list", json!({})).await.body["result"]["tools"].clone();
        let command = app.command("admin@club.example", &["games", "HT-98"]).await;
        let panel = app.panel(&admin).await.body.to_string();
        assert_eq!(
            (
                routes,
                tools.as_array().map_or(0, Vec::len),
                command.is_err(),
                panel.contains(r#""id":"games""#)
            ),
            ([404, 404], 0, true, false)
        );
    });
}

#[test]
fn a_user_with_the_tile_games_sync_is_refused_every_configure_route() {
    run(async {
        let app = TestApp::new(tile_games::module()).await;
        let sam = app.user("sam@club.example").await;
        app.grant_to_user("games-sync", "sam@club.example").await;
        // No season 1 yet: the sync and its status are let in, and find none
        assert_eq!(
            statuses(&app, &sam).await,
            [403, 403, 403, 403, 403, 200, 404, 404, 403]
        );
    });
}

#[test]
fn without_a_grant_a_user_gets_403_and_a_visitor_401() {
    run(async {
        let app = TestApp::new(tile_games::module()).await;
        let bob = app.user("bob@club.example").await;
        let visitor = app.anonymous();
        assert_eq!(
            (
                statuses(&app, &bob).await,
                statuses(&app, &visitor).await
            ),
            (vec![403; 9], vec![401; 9])
        );
    });
}

#[test]
fn a_public_grant_of_the_other_tiles_opens_nothing() {
    run(async {
        let app = TestApp::new(tile_games::module()).await;
        app.grant_to_public("games-admin").await;
        app.grant_to_public("games-sync").await;
        let visitor = app.anonymous();
        assert_eq!(statuses(&app, &visitor).await, [401; 9]);
    });
}
