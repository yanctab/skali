//! The module's MCP tools, through `/mcp`.

mod common;

use common::{app, Feed, ADMIN, URL};
use skali_module_api::serde_json::{self, Value};
use skali_testing::{json, run, TestApp};

/// The calendar with events of 2098 and one of the past, granted to the public.
async fn with_events() -> TestApp {
    let (app, _) = app().await;
    let yesterday = chrono::Utc::now() - chrono::Days::new(2);
    let events: String = [
        (
            "past",
            "Träning // P12",
            yesterday.format("%Y%m%dT120000Z").to_string(),
        ),
        ("a", "Match: A - B // F11", "20980816T100000".into()),
        ("b", "Träning // P12", "20980817T180000".into()),
        ("c", "Open court // ", "20980901T100000".into()),
    ]
    .iter()
    .map(|(uid, summary, start)| {
        format!("BEGIN:VEVENT\nUID:{uid}\nSUMMARY:{summary}\nDTSTART:{start}\nEND:VEVENT\n")
    })
    .collect();
    let feed = Feed::of(&events);
    app.command(ADMIN, &["source", "add", "club", "--url", URL])
        .await
        .unwrap();
    app.command(ADMIN, &["sync", "club", "--file", feed.path()])
        .await
        .unwrap();
    app.mcp_settings(true, true).await;
    app.grant_to_public("calendar").await;
    app
}

/// What a call of `tool` gives, or the words it is refused with.
async fn call(app: &TestApp, tool: &str, arguments: Value) -> Result<Value, String> {
    let params = json!({ "name": tool, "arguments": arguments });
    let result = app.mcp("tools/call", params).await.body["result"].clone();
    let text = result["content"][0]["text"]
        .as_str()
        .unwrap_or_else(|| panic!("no result: {result}"));
    match result["isError"].as_bool() {
        Some(true) => Err(text.to_string()),
        _ => Ok(serde_json::from_str(text).unwrap()),
    }
}

/// The titles `list_events` gives for the arguments.
async fn titles(app: &TestApp, arguments: Value) -> String {
    let events = call(app, "list_events", arguments).await.unwrap();
    let titles = events.as_array().unwrap().iter();
    let titles: Vec<&str> = titles
        .map(|event| event["title"].as_str().unwrap())
        .collect();
    titles.join(", ")
}

#[test]
fn list_events_lists_from_today_by_what_is_asked() {
    run(async {
        let app = with_events().await;
        let asked = [
            json!({}),
            json!({ "team": ["p12", "f11"], "club": false }),
            json!({ "kind": ["practice"], "season": "HT-98" }),
            json!({ "from": "2098-09-01", "origin": "svenskalag" }),
            json!({ "origin": "manual" }),
            json!({ "limit": 1 }),
        ];
        let mut given = Vec::new();
        for arguments in asked {
            given.push(titles(&app, arguments).await);
        }
        assert_eq!(
            given,
            [
                "Match: A - B, Träning, Open court",
                "Match: A - B, Träning",
                "Träning",
                "Open court",
                "",
                "Match: A - B",
            ]
        );
    });
}

#[test]
fn list_events_gives_the_id_and_origin_of_each_event() {
    run(async {
        let app = with_events().await;
        let events = call(&app, "list_events", json!({ "limit": 1 }))
            .await
            .unwrap();
        assert_eq!(
            (events[0]["id"].is_i64(), &events[0]["origin"]),
            (true, &json!("svenskalag"))
        );
    });
}

#[test]
fn list_events_says_what_it_cannot_read() {
    run(async {
        let app = with_events().await;
        let refused = call(&app, "list_events", json!({ "season": "autumn" })).await;
        assert_eq!(
            refused,
            Err("season is a half year, as VT-27 or HT-27".to_string())
        );
    });
}

#[test]
fn list_calendar_teams_gives_the_team_names() {
    run(async {
        let app = with_events().await;
        assert_eq!(
            call(&app, "list_calendar_teams", json!({})).await,
            Ok(json!(["F11", "P12"]))
        );
    });
}
