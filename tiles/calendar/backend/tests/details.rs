//! The description an event's details read: through the real router and over
//! MCP.

mod common;

use common::{app, Feed, ADMIN, URL};
use skali_module_api::serde_json::Value;
use skali_testing::{json, record_logs, run, Caller, TestApp};

/// What the three calendar tiles read an event's description from, before
/// its id.
const ROUTES: [&str; 3] = ["/events", "/team/events", "/games/events"];
const TILES: [&str; 3] = ["calendar", "team-calendar", "games"];

/// Words that stand in the descriptions and nowhere else.
const SECRET: &str = "Kim Example";

/// The calendar with an imported match, an imported practice and a match
/// added by hand, each with a description.
struct Calendar {
    app: TestApp,
    imported: i64,
    practice: i64,
    manual: i64,
}

async fn calendar() -> Calendar {
    let (app, admin) = app().await;
    let feed = Feed::of(&format!(
        "BEGIN:VEVENT\nUID:m\nSUMMARY:Match // F11\nDTSTART:20980810T100000\n\
         DESCRIPTION:Call {SECRET}\nEND:VEVENT\n\
         BEGIN:VEVENT\nUID:p\nSUMMARY:Träning // F11\nDTSTART:20980811T100000\n\
         DESCRIPTION:Ask {SECRET}\nEND:VEVENT\n"
    ));
    app.command(ADMIN, &["source", "add", "club", "--url", URL])
        .await
        .unwrap();
    app.command(ADMIN, &["sync", "club", "--file", feed.path()])
        .await
        .unwrap();
    let cup = json!({
        "kind": "cup",
        "title": "Summer cup",
        "starts_at": "2098-08-12T10:00",
        "ends_at": "2098-08-12T12:00",
        "description": format!("Meet {SECRET}"),
    });
    let manual = app.send(&admin, "POST", "/events", cup).await;
    let events = app.get(&admin, "/events").await.body["events"].clone();
    let id = |index: usize| events[index]["id"].as_i64().unwrap();
    Calendar {
        imported: id(0),
        practice: id(1),
        manual: manual.body["id"].as_i64().unwrap(),
        app,
    }
}

async fn description(app: &TestApp, caller: &Caller, route: &str, id: i64) -> (u16, Value) {
    let answer = app.get(caller, &format!("{route}/{id}/description")).await;
    (answer.status, answer.body["description"].clone())
}

#[test]
fn a_logged_in_user_who_may_see_an_event_reads_its_description() {
    run(async {
        let calendar = calendar().await;
        let app = &calendar.app;
        let member = app.user("member@club.example").await;
        for tile in TILES {
            app.grant_to_user(tile, "member@club.example").await;
        }
        let mut given = Vec::new();
        for route in ROUTES {
            for id in [calendar.imported, calendar.manual] {
                given.push(description(app, &member, route, id).await);
            }
        }
        let both = [
            (200, json!(format!("Call {SECRET}"))),
            (200, json!(format!("Meet {SECRET}"))),
        ];
        assert_eq!(given, [both.clone(), both.clone(), both].concat());
    });
}

#[test]
fn a_logged_in_user_who_may_not_see_an_event_gets_no_description() {
    run(async {
        let calendar = calendar().await;
        let app = &calendar.app;
        let outsider = app.user("outsider@club.example").await;
        let mut given = Vec::new();
        for route in ROUTES {
            given.push(description(app, &outsider, route, calendar.imported).await);
        }
        // The game schedule's grant opens no practice
        app.grant_to_user("games", "outsider@club.example").await;
        for route in ROUTES {
            given.push(description(app, &outsider, route, calendar.practice).await);
        }
        let none = Value::Null;
        assert_eq!(
            given,
            [403, 403, 403, 403, 403, 404].map(|status| (status, none.clone()))
        );
    });
}

#[test]
fn a_visitor_gets_no_description_from_any_route() {
    run(async {
        let calendar = calendar().await;
        let app = &calendar.app;
        for tile in TILES.into_iter().chain(["weekend-post"]) {
            app.grant_to_public(tile).await;
        }
        let visitor = app.anonymous();
        let mut paths: Vec<String> = [
            "/events",
            "/team/events?team=F11",
            "/games",
            "/seasons",
            "/games/seasons",
            "/weekend-post",
            "/weekend-post/weekend",
            "/weekend-post/sample",
        ]
        .map(String::from)
        .to_vec();
        let mut told = Vec::new();
        for id in [calendar.imported, calendar.practice, calendar.manual] {
            paths.push(format!("/events/{id}"));
            paths.extend(ROUTES.map(|route| format!("{route}/{id}/description")));
        }
        for path in &paths {
            let body = app.get(&visitor, path).await.body;
            if body.to_string().contains(SECRET) {
                told.push(path);
            }
        }
        // Nothing to read is said as of an event without a description, so
        // that the page is not sent away as one that is not permitted
        let own = description(app, &visitor, "/events", calendar.imported).await;
        assert_eq!((told, own), (Vec::<&String>::new(), (200, json!(""))));
    });
}

#[test]
fn no_mcp_tool_gives_a_description() {
    run(async {
        let calendar = calendar().await;
        let app = &calendar.app;
        app.mcp_settings(true, true).await;
        for tile in TILES.into_iter().chain(["weekend-post"]) {
            app.grant_to_public(tile).await;
        }
        let list = app.mcp("tools/list", json!({})).await.body;
        let mut told = Vec::new();
        let mut answered = 0;
        for tool in list["result"]["tools"].as_array().unwrap() {
            let params = json!({ "name": tool["name"], "arguments": {} });
            let answer = app.mcp("tools/call", params).await.body.to_string();
            // The match and the cup are listed, so there was something to tell
            answered += usize::from(answer.contains("Summer cup"));
            if answer.contains(SECRET) {
                told.push(tool["name"].clone());
            }
        }
        assert_eq!((told, answered), (Vec::<Value>::new(), 2));
    });
}

#[test]
fn no_description_is_logged() {
    // On one thread, so that the lines are caught
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let logged = runtime.block_on(async {
        let calendar = calendar().await;
        let app = &calendar.app;
        app.mcp_settings(true, true).await;
        app.grant_to_public("calendar").await;
        let admin = app.admin().await;
        let visitor = app.anonymous();
        let logs = record_logs();
        for caller in [&admin, &visitor] {
            for id in [calendar.imported, calendar.manual] {
                description(app, caller, "/events", id).await;
            }
        }
        let params = json!({ "name": "list_events", "arguments": {} });
        app.mcp("tools/call", params).await;
        logs.text()
    });
    // Lines were caught: the queries log their SQL, which names the column
    assert_eq!(
        (
            logged.contains("SELECT description FROM calendar.event"),
            logged.contains(SECRET)
        ),
        (true, false)
    );
}
