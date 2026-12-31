//! The module's MCP tools, through `/mcp`.

mod common;

use chrono::{Datelike, NaiveDate};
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

/// A day in the past that a sync still keeps.
fn past() -> NaiveDate {
    let now = chrono::Utc::now().with_timezone(&chrono_tz::Europe::Stockholm);
    now.date_naive() - chrono::Days::new(10)
}

/// The half year that `day` is in.
fn season_of(day: NaiveDate) -> String {
    let half = if day.month() <= 6 { "VT" } else { "HT" };
    format!("{half}-{:02}", day.year() % 100)
}

/// The calendar with a game in the past and, in the autumn of 2098, two games
/// of which one is cancelled, and a practice; the game schedule is public.
async fn with_games() -> TestApp {
    let (app, _) = app().await;
    let events = format!(
        "BEGIN:VEVENT\nUID:past\nSUMMARY:Match: Example Club - Old Club // P10 Example Club\n\
         DTSTART:{}T120000Z\nEND:VEVENT\n\
         BEGIN:VEVENT\nUID:a\n\
         SUMMARY:Match: Example Club - Visiting Club (Autumn series) // P12 Example Club\n\
         DTSTART:20980816T100000\nDTEND:20980816T113000\n\
         DESCRIPTION:Samling: kl 09:15\nLOCATION:Example Field\\, pitch 2\nEND:VEVENT\n\
         BEGIN:VEVENT\nUID:b\nSUMMARY:Match: A - Example Club // F11 Example Club\n\
         DTSTART:20980817T100000\nSTATUS:CANCELLED\nEND:VEVENT\n\
         BEGIN:VEVENT\nUID:c\nSUMMARY:Träning // F9 Example Club\n\
         DTSTART:20980818T100000\nEND:VEVENT\n",
        past().format("%Y%m%d")
    );
    let feed = Feed::of(&events);
    let add = ["source", "add", "club", "--url", URL];
    let add = [&add[..], &["--team-suffix", "Example Club"]].concat();
    app.command(ADMIN, &add).await.unwrap();
    app.command(ADMIN, &["sync", "club", "--file", feed.path()])
        .await
        .unwrap();
    app.mcp_settings(true, true).await;
    app.grant_to_public("games").await;
    app
}

/// The day and status of each of the games `list_games` gives.
async fn days(app: &TestApp, arguments: Value) -> Vec<(String, String)> {
    let games = call(app, "list_games", arguments).await.unwrap();
    let games = games.as_array().unwrap().iter();
    games
        .map(|game| {
            let day = game["starts_at"].as_str().unwrap()[..10].to_string();
            (day, game["status"].as_str().unwrap().to_string())
        })
        .collect()
}

fn day(day: &str, status: &str) -> (String, String) {
    (day.to_string(), status.to_string())
}

/// The names of the tools an anonymous caller lists.
async fn tools(app: &TestApp) -> Vec<String> {
    let answer = app.mcp("tools/list", json!({})).await;
    let tools = answer.body["result"]["tools"].as_array();
    tools
        .map(Vec::as_slice)
        .unwrap_or_default()
        .iter()
        .map(|tool| tool["name"].as_str().unwrap().to_string())
        .collect()
}

#[test]
fn an_anonymous_caller_lists_the_game_tools_only_while_the_games_are_public() {
    run(async {
        let (app, _) = app().await;
        app.mcp_settings(true, true).await;
        let ungranted = tools(&app).await;
        app.grant_to_public("games").await;
        let granted = tools(&app).await;
        assert_eq!(
            (ungranted, granted),
            (
                vec![],
                vec![
                    "list_games".to_string(),
                    "list_game_clashes".to_string(),
                    "list_seasons".to_string(),
                    "list_weekend_home_games".to_string()
                ]
            )
        );
    });
}

#[test]
fn list_games_starts_today_with_the_cancelled_games_and_takes_what_is_asked() {
    run(async {
        let app = with_games().await;
        let asked = [
            json!({}),
            json!({ "limit": 1 }),
            json!({ "team": ["f11"] }),
            json!({ "status": "scheduled" }),
            json!({ "season": season_of(past()), "to": past().to_string() }),
        ];
        let mut given = Vec::new();
        for arguments in asked {
            given.push(days(&app, arguments).await);
        }
        let (first, second) = (
            day("2098-08-16", "scheduled"),
            day("2098-08-17", "cancelled"),
        );
        assert_eq!(
            given,
            [
                vec![first.clone(), second.clone()],
                vec![first.clone()],
                vec![second],
                vec![first],
                vec![day(&past().to_string(), "scheduled")],
            ]
        );
    });
}

#[test]
fn list_games_gives_each_game_with_its_id_origin_and_season() {
    run(async {
        let app = with_games().await;
        let games = call(&app, "list_games", json!({ "limit": 1 }))
            .await
            .unwrap();
        assert!(games[0]["id"].is_i64());
        assert_eq!(
            games,
            json!([{
                "id": games[0]["id"],
                "origin": "svenskalag",
                "season": "HT-98",
                "team": "P12",
                "kind": "match",
                "title": "Match: Example Club - Visiting Club (Autumn series)",
                "home": "Example Club",
                "away": "Visiting Club",
                "series": "Autumn series",
                "venue": "Example Field, pitch 2",
                "starts_at": "2098-08-16T10:00:00+02:00",
                "ends_at": "2098-08-16T11:30:00+02:00",
                "all_day": false,
                "gathers_at": "2098-08-16T09:15:00+02:00",
                "status": "scheduled",
            }])
        );
    });
}

#[test]
fn list_games_refuses_what_it_cannot_take_with_a_message() {
    run(async {
        let app = with_games().await;
        let mut answers = Vec::new();
        for arguments in [
            json!({ "limit": 0 }),
            json!({ "limit": 201 }),
            json!({ "status": "moved" }),
        ] {
            answers.push(call(&app, "list_games", arguments).await.unwrap_err());
        }
        assert_eq!(
            answers,
            [
                "limit is from 1 to 200",
                "limit is from 1 to 200",
                "status is scheduled or cancelled",
            ]
        );
    });
}

#[test]
fn list_seasons_gives_the_seasons_of_the_games_with_their_teams_the_latest_first() {
    run(async {
        let app = with_games().await;
        let seasons = call(&app, "list_seasons", json!({})).await.unwrap();
        assert_eq!(
            (
                &seasons[0],
                &seasons[1]["name"],
                &seasons[1]["teams"],
                seasons.as_array().unwrap().len()
            ),
            (
                &json!({
                    "name": "HT-98",
                    "starts_on": "2098-07-01",
                    "ends_on": "2098-12-31",
                    "teams": ["F11", "P12"],
                }),
                &json!(season_of(past())),
                &json!(["P10"]),
                2
            )
        );
    });
}
