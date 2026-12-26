//! The module's MCP tools, through `/mcp`.

use chrono::{Datelike, Days, NaiveDate, Utc};
use skali_module_api::serde_json::{self, Value};
use skali_testing::{json, run, Caller, TestApp};

const ADMIN: &str = "admin@club.example";
const FEED: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/example-club.ics"
);

/// Makes the season and syncs it from the feed at `file`.
async fn synced(app: &TestApp, half: &str, year: &str, name: &str, file: &str) {
    let commands: [&[&str]; 3] = [
        &["seasons", "add", "--half", half, "--year", year],
        &[
            "seasons",
            "set-source",
            name,
            "--url",
            "https://calendar.example/feed.ics",
            "--team-suffix",
            "Example Club",
            "--cup-word",
            "cup",
        ],
        &["sync", name, "--file", file],
    ];
    for command in commands {
        app.command(ADMIN, command).await.unwrap();
    }
}

/// A day in the past. A sync keeps no game older than 30 days, so it is a
/// recent one.
fn past() -> NaiveDate {
    let now = Utc::now().with_timezone(&chrono_tz::Europe::Stockholm);
    now.date_naive() - Days::new(10)
}

/// The half, year and name of the season that `day` is in.
fn season_of(day: NaiveDate) -> (&'static str, String, String) {
    let (half, prefix) = match day.month() {
        1..=6 => ("spring", "VT"),
        _ => ("autumn", "HT"),
    };
    let name = format!("{prefix}-{:02}", day.year() % 100);
    (half, day.year().to_string(), name)
}

/// The app with the season of a game in the past and the autumn of 2098, both
/// synced, and the games granted to the public.
async fn with_games() -> TestApp {
    let app = TestApp::new(tile_games::module()).await;
    app.admin().await;
    let feed = std::fs::read_to_string(FEED).unwrap();
    let game = format!(
        "BEGIN:VEVENT
UID:past@calendar.example
SUMMARY:Match: Example Club - Old Club // P10 Example Club
DTSTART:{}T120000Z
END:VEVENT
END:VCALENDAR",
        past().format("%Y%m%d")
    );
    let file = std::env::temp_dir().join(format!(
        "skali-games-mcp-{}-{:?}.ics",
        std::process::id(),
        std::thread::current().id()
    ));
    std::fs::write(&file, feed.replace("END:VCALENDAR", &game)).unwrap();
    let file = file.to_str().unwrap();
    let (half, year, name) = season_of(past());
    synced(&app, half, &year, &name, file).await;
    synced(&app, "autumn", "2098", "HT-98", file).await;
    std::fs::remove_file(file).unwrap();
    app.mcp_settings(true, true).await;
    app.grant_to_public("games").await;
    app
}

/// The text a call of `tool` gives.
async fn call(app: &TestApp, tool: &str, arguments: Value) -> String {
    let params = json!({ "name": tool, "arguments": arguments });
    let answer = app.mcp("tools/call", params).await;
    answer.body["result"]["content"][0]["text"]
        .as_str()
        .unwrap_or_else(|| panic!("no result: {}", answer.body))
        .to_string()
}

/// The games `list_games` gives.
async fn games(app: &TestApp, arguments: Value) -> Vec<Value> {
    let text = call(app, "list_games", arguments).await;
    serde_json::from_str(&text).unwrap_or_else(|_| panic!("no games: {text}"))
}

/// The day and status of each of the games `list_games` gives.
async fn days(app: &TestApp, arguments: Value) -> Vec<(String, Value)> {
    let games = games(app, arguments).await;
    games
        .iter()
        .map(|game| {
            let day = game["starts_at"].as_str().unwrap()[..10].to_string();
            (day, game["status"].clone())
        })
        .collect()
}

fn day(day: &str, status: &str) -> (String, Value) {
    (day.to_string(), json!(status))
}

/// The name and the read-only hint of every tool an anonymous caller lists.
async fn tools(app: &TestApp) -> Vec<(Value, Value)> {
    let answer = app.mcp("tools/list", json!({})).await;
    let tools = answer.body["result"]["tools"].as_array();
    tools
        .map(Vec::as_slice)
        .unwrap_or_default()
        .iter()
        .map(|tool| {
            (
                tool["name"].clone(),
                tool["annotations"]["readOnlyHint"].clone(),
            )
        })
        .collect()
}

#[test]
fn an_anonymous_caller_lists_the_three_tools_only_while_the_games_are_public() {
    run(async {
        let app = TestApp::new(tile_games::module()).await;
        app.mcp_settings(true, true).await;
        let ungranted = tools(&app).await;
        app.grant_to_public("games").await;
        let granted = tools(&app).await;
        app.mcp_settings(true, false).await;
        let closed = tools(&app).await;
        assert_eq!(
            (ungranted, granted, closed),
            (
                vec![],
                vec![
                    (json!("list_games"), json!(true)),
                    (json!("list_seasons"), json!(true)),
                    (json!("list_weekend_home_games"), json!(true)),
                ],
                vec![]
            )
        );
    });
}

#[test]
fn list_games_starts_today_with_the_cancelled_games_and_stops_at_its_limit() {
    run(async {
        let app = with_games().await;
        assert_eq!(
            days(&app, json!({ "limit": 2 })).await,
            [
                day("2098-08-16", "scheduled"),
                day("2098-08-17", "cancelled")
            ]
        );
    });
}

#[test]
fn list_games_of_a_season_starts_at_its_first_day() {
    run(async {
        let app = with_games().await;
        let (_, _, season) = season_of(past());
        assert_eq!(
            days(&app, json!({ "season": season })).await,
            [day(&past().to_string(), "scheduled")]
        );
    });
}

#[test]
fn list_games_gives_each_game_with_the_name_of_its_season_and_no_ids() {
    run(async {
        let app = with_games().await;
        assert_eq!(
            games(&app, json!({ "limit": 1 })).await,
            [json!({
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
            })]
        );
    });
}

#[test]
fn list_games_refuses_a_limit_outside_1_to_200_with_a_message() {
    run(async {
        let app = with_games().await;
        let mut answers = Vec::new();
        for limit in [0, 201] {
            answers.push(call(&app, "list_games", json!({ "limit": limit })).await);
        }
        assert_eq!(answers, ["limit is from 1 to 200"; 2]);
    });
}

#[test]
fn list_seasons_gives_each_season_with_its_teams_sorted_the_latest_first() {
    run(async {
        let app = with_games().await;
        let text = call(&app, "list_seasons", json!({})).await;
        let seasons: Vec<Value> = serde_json::from_str(&text).unwrap();
        let (_, _, recent) = season_of(past());
        assert_eq!(
            (&seasons[0], &seasons[1]["name"], &seasons[1]["teams"]),
            (
                &json!({
                    "name": "HT-98",
                    "starts_on": "2098-07-01",
                    "ends_on": "2098-12-31",
                    "teams": ["F11", "P12"],
                }),
                &json!(recent),
                &json!(["P10"])
            )
        );
    });
}

/// Next weekend, as `GET /weekend-post` has it.
async fn next_weekend(app: &TestApp, admin: &Caller) -> (NaiveDate, NaiveDate) {
    let weekend = app.get(admin, "/weekend-post/weekend").await.body;
    let day = |name: &str| weekend[name].as_str().unwrap().parse().unwrap();
    (day("saturday"), day("sunday"))
}

/// A match of `team` against `opponent` at `hour` of `date`.
fn event(uid: &str, date: NaiveDate, hour: &str, team: &str, opponent: &str) -> String {
    format!(
        "BEGIN:VEVENT\nUID:{uid}\n\
         SUMMARY:Match: Example Club - {opponent} // {team} Example Club\n\
         DTSTART;TZID=Europe/Stockholm:{}T{hour}0000\nLOCATION:Sport Hall\nEND:VEVENT\n",
        date.format("%Y%m%d")
    )
}

/// Stores the events in the seasons of `days`, saves "sport hall" as the home
/// venue and grants the games to the public.
async fn with_home_games(app: &TestApp, admin: &Caller, days: &[NaiveDate], events: &[String]) {
    let file = std::env::temp_dir().join(format!(
        "skali-games-mcp-home-{}-{:?}.ics",
        std::process::id(),
        std::thread::current().id()
    ));
    let events = events.concat();
    std::fs::write(&file, format!("BEGIN:VCALENDAR\n{events}END:VCALENDAR\n")).unwrap();
    let mut seasons: Vec<_> = days.iter().copied().map(season_of).collect();
    seasons.dedup();
    for (half, year, name) in &seasons {
        synced(app, half, year, name, file.to_str().unwrap()).await;
    }
    std::fs::remove_file(file).unwrap();
    let venues = json!({ "home_venues": ["sport hall"] });
    let path = "/admin/weekend-post/settings";
    let answer = app.send(admin, "PUT", path, venues).await;
    assert_eq!(answer.status, 200, "{}", answer.body);
    app.mcp_settings(true, true).await;
    app.grant_to_public("games").await;
}

/// What `list_weekend_home_games` gives.
async fn home_games(app: &TestApp, arguments: Value) -> Value {
    let text = call(app, "list_weekend_home_games", arguments).await;
    serde_json::from_str(&text).unwrap_or_else(|_| panic!("no games: {text}"))
}

/// The time of day, teams and opponent of a game.
type Told = (String, Value, Value);

/// What is told of each game of each day.
fn told(answer: &Value) -> Vec<(Value, Vec<Told>)> {
    let games = |day: &Value| {
        let games = day["games"].as_array().unwrap().iter();
        games
            .map(|game| {
                let time = game["starts_at"].as_str().unwrap()[11..16].to_string();
                (time, game["teams"].clone(), game["opponent"].clone())
            })
            .collect()
    };
    let days = answer["days"].as_array().unwrap().iter();
    days.map(|day| (day["date"].clone(), games(day))).collect()
}

fn game(time: &str, team: &str, opponent: &str) -> Told {
    (time.to_string(), json!([team]), json!(opponent))
}

#[test]
fn list_weekend_home_games_gives_next_weekends_home_games_by_day() {
    run(async {
        let app = TestApp::new(tile_games::module()).await;
        let admin = app.admin().await;
        let (saturday, sunday) = next_weekend(&app, &admin).await;
        let friday = saturday - Days::new(1);
        let events = [
            event("a", sunday, "11", "P12", "North IF"),
            event("b", saturday, "14", "F11", "South BK"),
            event("c", saturday, "10", "P12", "East IK"),
            event("d", saturday, "12", "P10", "West IK").replace("Sport Hall", "Away Arena"),
            event("e", friday, "10", "P10", "Old Club"),
        ];
        with_home_games(&app, &admin, &[saturday, sunday], &events).await;

        let answer = home_games(&app, json!({})).await;

        assert_eq!(
            (&answer["saturday"], &answer["sunday"], told(&answer)),
            (
                &json!(saturday),
                &json!(sunday),
                vec![
                    (
                        json!(saturday),
                        vec![
                            game("10:00", "P12", "East IK"),
                            game("14:00", "F11", "South BK"),
                        ]
                    ),
                    (json!(sunday), vec![game("11:00", "P12", "North IF")]),
                ]
            )
        );
    });
}

/// 16 and 17 August 2098, a Saturday and a Sunday.
fn august() -> (NaiveDate, NaiveDate) {
    let day = |day: &str| day.parse().unwrap();
    (day("2098-08-16"), day("2098-08-17"))
}

#[test]
fn list_weekend_home_games_takes_the_weekend_of_a_date() {
    run(async {
        let app = TestApp::new(tile_games::module()).await;
        let admin = app.admin().await;
        let (saturday, sunday) = august();
        let events = [event("a", saturday, "10", "P12", "North IF")];
        with_home_games(&app, &admin, &[saturday], &events).await;

        let mut weekends = Vec::new();
        // The Saturday, the Sunday and the Monday before
        for date in [saturday, sunday, saturday - Days::new(5)] {
            let answer = home_games(&app, json!({ "weekend": date })).await;
            weekends.push((answer["saturday"].clone(), told(&answer).len()));
        }

        assert_eq!(weekends, vec![(json!(saturday), 1); 3]);
    });
}

#[test]
fn list_weekend_home_games_refuses_a_weekend_that_is_not_a_date() {
    run(async {
        let app = with_games().await;
        let mut answers = Vec::new();
        for weekend in ["next", "2098-02-30", "+262142-12-31"] {
            let arguments = json!({ "weekend": weekend });
            answers.push(call(&app, "list_weekend_home_games", arguments).await);
        }
        assert_eq!(answers, ["weekend is a date, as 2027-02-06"; 3]);
    });
}

#[test]
fn list_weekend_home_games_gives_an_internal_game_once_with_both_teams() {
    run(async {
        let app = TestApp::new(tile_games::module()).await;
        let admin = app.admin().await;
        let (saturday, _) = august();
        let events = ["F11", "P12"].map(|team| event(team, saturday, "10", team, "Example Club 2"));
        with_home_games(&app, &admin, &[saturday], &events).await;

        let answer = home_games(&app, json!({ "weekend": saturday })).await;

        let games = vec![("10:00".to_string(), json!(["F11", "P12"]), Value::Null)];
        assert_eq!(told(&answer), [(json!(saturday), games)]);
    });
}

#[test]
fn list_weekend_home_games_gives_a_cup_of_two_teams_once_per_team() {
    run(async {
        let app = TestApp::new(tile_games::module()).await;
        let admin = app.admin().await;
        let (saturday, _) = august();
        let cup = |team: &str| {
            format!(
                "BEGIN:VEVENT\nUID:cup-{team}\nSUMMARY:Example Cup // {team} Example Club\n\
                 DTSTART;VALUE=DATE:{}\nLOCATION:Sport Hall\nEND:VEVENT\n",
                saturday.format("%Y%m%d")
            )
        };
        with_home_games(&app, &admin, &[saturday], &[cup("F11"), cup("P12")]).await;

        let answer = home_games(&app, json!({ "weekend": saturday })).await;

        let mut teams: Vec<Value> = answer["days"][0]["games"]
            .as_array()
            .unwrap()
            .iter()
            .map(|game| game["teams"].clone())
            .collect();
        teams.sort_by_key(|teams| teams.to_string());
        assert_eq!(teams, [json!(["F11"]), json!(["P12"])]);
    });
}

#[test]
fn list_weekend_home_games_marks_the_cancelled_and_the_all_day_games() {
    run(async {
        let app = TestApp::new(tile_games::module()).await;
        let admin = app.admin().await;
        let (saturday, _) = august();
        let cancelled = |event: String| event.replace("END:VEVENT", "STATUS:CANCELLED\nEND:VEVENT");
        let cup = format!(
            "BEGIN:VEVENT\nUID:cup\nSUMMARY:Example Cup // P10 Example Club\n\
             DTSTART;VALUE=DATE:{}\nLOCATION:Sport Hall\nEND:VEVENT\n",
            saturday.format("%Y%m%d")
        );
        // An internal game of which one entry alone is cancelled is not one
        let events = [
            cup,
            event("a", saturday, "10", "F11", "Example Club 2"),
            cancelled(event("b", saturday, "10", "P12", "Example Club 2")),
        ];
        with_home_games(&app, &admin, &[saturday], &events).await;

        let answer = home_games(&app, json!({ "weekend": saturday })).await;

        let mut marked: Vec<String> = answer["days"][0]["games"]
            .as_array()
            .unwrap()
            .iter()
            .map(|game| {
                let (teams, status) = (&game["teams"], &game["status"]);
                format!("{teams} {status} {}", game["all_day"])
            })
            .collect();
        marked.sort();
        assert_eq!(
            marked,
            [
                r#"["F11"] "scheduled" false"#,
                r#"["P10"] "scheduled" true"#,
                r#"["P12"] "cancelled" false"#,
            ]
        );
    });
}

#[test]
fn list_weekend_home_games_says_when_no_home_venues_are_saved() {
    run(async {
        let app = with_games().await;
        assert_eq!(
            call(&app, "list_weekend_home_games", json!({})).await,
            "no home venues are saved, so home games cannot be told apart; an admin sets the \
             home venues on the Weekend post tab of the games settings"
        );
    });
}

#[test]
fn list_weekend_home_games_tells_the_llm_what_it_gives() {
    run(async {
        let app = with_games().await;
        let answer = app.mcp("tools/list", json!({})).await;
        let tools = answer.body["result"]["tools"].as_array().unwrap();
        let tool = tools
            .iter()
            .find(|tool| tool["name"] == "list_weekend_home_games")
            .unwrap();
        let description = tool["description"].as_str().unwrap();
        let untold: Vec<&str> = [
            "played at the club's home venues",
            "status cancelled",
            "all_day",
            "teams are the club's own",
            "list_games",
        ]
        .into_iter()
        .filter(|told| !description.contains(told))
        .collect();
        assert_eq!(untold, Vec::<&str>::new(), "{description}");
    });
}
