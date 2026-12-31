//! The tool of next weekend's home games, through `/mcp`.

mod common;

use chrono::{Days, NaiveDate};
use common::{Feed, ADMIN, URL};
use skali_module_api::serde_json::{self, Value};
use skali_testing::{json, run, Caller, TestApp};

/// What a call of `tool` gives, or the words it is refused with.
async fn call(app: &TestApp, tool: &str, arguments: Value) -> String {
    let params = json!({ "name": tool, "arguments": arguments });
    let result = app.mcp("tools/call", params).await.body["result"].clone();
    let text = result["content"][0]["text"].as_str();
    text.unwrap_or_else(|| panic!("no result: {result}"))
        .to_string()
}

/// An app with an admin, no venues saved and the game schedule granted to the public.
async fn public() -> TestApp {
    let app = common::calendar().await;
    app.admin().await;
    app.mcp_settings(true, true).await;
    app.grant_to_public("games").await;
    app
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

/// Stores the events by a sync, saves "sport hall" as the home venue and
/// grants the game schedule to the public.
async fn with_home_games(app: &TestApp, admin: &Caller, events: &[String]) {
    let feed = Feed::of(&events.concat());
    let add = [
        "source",
        "add",
        "club",
        "--url",
        URL,
        "--team-suffix",
        "Example Club",
        "--cup-word",
        "cup",
    ];
    app.command(ADMIN, &add).await.unwrap();
    app.command(ADMIN, &["sync", "club", "--file", feed.path()])
        .await
        .unwrap();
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
        let app = common::calendar().await;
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
        with_home_games(&app, &admin, &events).await;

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
        let app = common::calendar().await;
        let admin = app.admin().await;
        let (saturday, sunday) = august();
        let events = [event("a", saturday, "10", "P12", "North IF")];
        with_home_games(&app, &admin, &events).await;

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
        let app = public().await;
        let mut answers = Vec::new();
        for weekend in ["next", "2098-02-30", "+262142-12-31"] {
            let arguments = json!({ "weekend": weekend });
            answers.push(call(&app, "list_weekend_home_games", arguments).await);
        }
        assert_eq!(answers, ["weekend is a date, as 2027-02-06"; 3]);
    });
}

#[test]
fn list_weekend_home_games_gives_both_clubs_of_a_game_without_one_of_the_clubs_teams() {
    run(async {
        let app = common::calendar().await;
        let admin = app.admin().await;
        let (saturday, _) = august();
        // A match without a team in its title is none of the club's
        let others = event("a", saturday, "10", "P12", "North IF").replace(
            "Match: Example Club - North IF // P12 Example Club",
            "Match: South BK - West IBK",
        );
        let events = [others, event("b", saturday, "12", "P12", "North IF")];
        with_home_games(&app, &admin, &events).await;

        let answer = home_games(&app, json!({ "weekend": saturday })).await;

        // Who plays, without the time, the venue and the like
        let sides: Vec<Value> = answer["days"][0]["games"]
            .as_array()
            .unwrap()
            .iter()
            .map(|game| {
                let mut game = game.as_object().unwrap().clone();
                for other in [
                    "starts_at",
                    "ends_at",
                    "venue",
                    "series",
                    "status",
                    "all_day",
                ] {
                    game.remove(other);
                }
                Value::Object(game)
            })
            .collect();
        assert_eq!(
            sides,
            [
                json!({ "teams": [], "host": "South BK", "opponent": "West IBK" }),
                json!({ "teams": ["P12"], "opponent": "North IF" }),
            ]
        );
    });
}

#[test]
fn list_weekend_home_games_gives_an_internal_game_once_with_both_teams() {
    run(async {
        let app = common::calendar().await;
        let admin = app.admin().await;
        let (saturday, _) = august();
        let events = ["F11", "P12"].map(|team| event(team, saturday, "10", team, "Example Club 2"));
        with_home_games(&app, &admin, &events).await;

        let answer = home_games(&app, json!({ "weekend": saturday })).await;

        let games = vec![("10:00".to_string(), json!(["F11", "P12"]), Value::Null)];
        assert_eq!(told(&answer), [(json!(saturday), games)]);
    });
}

#[test]
fn list_weekend_home_games_gives_a_cup_of_two_teams_once_per_team() {
    run(async {
        let app = common::calendar().await;
        let admin = app.admin().await;
        let (saturday, _) = august();
        let cup = |team: &str| {
            format!(
                "BEGIN:VEVENT\nUID:cup-{team}\nSUMMARY:Example Cup // {team} Example Club\n\
                 DTSTART;VALUE=DATE:{}\nLOCATION:Sport Hall\nEND:VEVENT\n",
                saturday.format("%Y%m%d")
            )
        };
        with_home_games(&app, &admin, &[cup("F11"), cup("P12")]).await;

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
        let app = common::calendar().await;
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
        with_home_games(&app, &admin, &events).await;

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
        let app = public().await;
        assert_eq!(
            call(&app, "list_weekend_home_games", json!({})).await,
            "no home venues are saved, so home games cannot be told apart; an admin sets the \
             home venues on the Text and venues tab of the Weekend post settings"
        );
    });
}

/// Whether an anonymous caller is offered `list_weekend_home_games`.
async fn listed(app: &TestApp) -> bool {
    let answer = app.mcp("tools/list", json!({})).await;
    let tools = answer.body["result"]["tools"].as_array().cloned();
    tools
        .unwrap_or_default()
        .iter()
        .any(|tool| tool["name"] == "list_weekend_home_games")
}

#[test]
fn list_weekend_home_games_is_public_only_with_the_game_schedule() {
    run(async {
        let app = common::calendar().await;
        app.admin().await;
        app.mcp_settings(true, true).await;
        app.grant_to_public("calendar").await;
        let with_calendar = listed(&app).await;
        app.grant_to_public("games").await;
        let with_games = listed(&app).await;
        assert_eq!((with_calendar, with_games), (false, true));
    });
}

#[test]
fn list_weekend_home_games_tells_the_llm_what_it_gives() {
    run(async {
        let app = public().await;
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
            "A game with empty teams is between two other clubs",
            "host, at home, and opponent, away",
            "neither is the club's team",
            "list_games",
        ]
        .into_iter()
        .filter(|told| !description.contains(told))
        .collect();
        assert_eq!(untold, Vec::<&str>::new(), "{description}");
    });
}
