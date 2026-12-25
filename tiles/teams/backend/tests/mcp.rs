//! The module's MCP tool, through `/mcp`.

#[path = "support/site.rs"]
#[allow(dead_code)]
mod site;

use site::Site;
use skali_module_api::serde_json::{self, Value};
use skali_module_api::sqlx;
use skali_testing::{json, run, TestApp};

/// Teams in every state, as syncs and admins leave them.
const STORED: &str = "
    INSERT INTO teams.team (name, origin, source_ref, group_heading, status, position)
    VALUES ('Östra flickor', 'svenskalag', '/ostra', 'Youth', 'active', 0),
           ('Äldre herrar', 'manual', NULL, '', 'active', 1),
           ('Gone', 'svenskalag', '/gone', 'Youth', 'delisted', 2),
           ('Camp', 'svenskalag', '/camp', 'Youth', 'removed', 3);

    INSERT INTO teams.coach (team_id, name, role, origin, position)
    SELECT id, c.name, c.role, c.origin, c.position FROM teams.team,
        (VALUES ('Åsa Exempel', 'Tränare', 'svenskalag', 0),
                ('Kim Sample', 'Ledare', 'manual', 1))
        AS c (name, role, origin, position)
    WHERE team.name = 'Östra flickor';

    INSERT INTO teams.coach (team_id, name, role, origin, position)
    SELECT id, 'Örjan Exempel', 'Ledare', 'manual', 0 FROM teams.team
    WHERE name = 'Äldre herrar';

    INSERT INTO teams.practice
        (team_id, weekday, starts_at, ends_at, venue, note, origin, position)
    SELECT id, 1, '18:00', '19:30', 'North hall', 'every other week', 'svenskalag', 0
    FROM teams.team WHERE name = 'Östra flickor'";

/// The app with the teams of [`STORED`], MCP open to anonymous callers and
/// `teams` granted to the public.
async fn with_teams() -> TestApp {
    let app = TestApp::new(tile_teams::module()).await;
    app.admin().await;
    sqlx::raw_sql(STORED).execute(app.db()).await.unwrap();
    app.mcp_settings(true, true).await;
    app.grant_to_public("teams").await;
    app
}

/// What a call of `list_teams` gives.
async fn list_teams(app: &TestApp, arguments: Value) -> Value {
    let params = json!({ "name": "list_teams", "arguments": arguments });
    let answer = app.mcp("tools/call", params).await;
    let text = answer.body["result"]["content"][0]["text"].as_str();
    text.and_then(|text| serde_json::from_str(text).ok())
        .unwrap_or_else(|| panic!("no teams: {}", answer.body))
}

#[test]
fn list_teams_gives_the_active_teams_with_coaches_and_practices_and_nothing_else() {
    run(async {
        let app = with_teams().await;
        assert_eq!(
            list_teams(&app, json!({})).await,
            json!([
                {
                    "name": "Östra flickor",
                    "group": "Youth",
                    "coaches": [
                        { "name": "Åsa Exempel", "role": "Tränare" },
                        { "name": "Kim Sample", "role": "Ledare" }
                    ],
                    "practices": [{
                        "weekday": "monday", "starts_at": "18:00", "ends_at": "19:30",
                        "venue": "North hall", "note": "every other week"
                    }]
                },
                {
                    "name": "Äldre herrar",
                    "group": "",
                    "coaches": [{ "name": "Örjan Exempel", "role": "Ledare" }],
                    "practices": []
                }
            ])
        );
    });
}

/// The names of the teams `list_teams` gives.
async fn names(app: &TestApp, arguments: Value) -> Vec<Value> {
    let teams = list_teams(app, arguments).await;
    let teams = teams.as_array().expect("a list of teams");
    teams.iter().map(|team| team["name"].clone()).collect()
}

#[test]
fn team_and_coach_narrow_the_list_ignoring_case_also_of_swedish_letters() {
    run(async {
        let app = with_teams().await;
        let mut answers = Vec::new();
        for arguments in [
            json!({ "team": "östra" }),
            json!({ "team": "ÄLDRE" }),
            json!({ "coach": "åsa" }),
            json!({ "coach": "ÖRJAN" }),
            json!({ "team": "herrar", "coach": "exempel" }),
            json!({ "team": "herrar", "coach": "åsa" }),
        ] {
            answers.push(names(&app, arguments).await);
        }
        let east = vec![json!("Östra flickor")];
        let older = vec![json!("Äldre herrar")];
        assert_eq!(
            answers,
            [
                east.clone(),
                older.clone(),
                east,
                older.clone(),
                older,
                vec![]
            ]
        );
    });
}

/// What `tools/list` gives an anonymous caller.
async fn tools(app: &TestApp) -> Vec<Value> {
    let answer = app.mcp("tools/list", json!({})).await;
    let tools = answer.body["result"]["tools"].as_array();
    tools.cloned().unwrap_or_default()
}

#[test]
fn an_anonymous_caller_lists_and_calls_the_tool_only_while_teams_is_public() {
    run(async {
        let app = TestApp::new(tile_teams::module()).await;
        app.mcp_settings(true, true).await;
        let mut answers = Vec::new();
        for granted in [false, true] {
            if granted {
                app.grant_to_public("teams").await;
            }
            let listed: Vec<Value> = tools(&app)
                .await
                .iter()
                .map(|tool| tool["name"].clone())
                .collect();
            let params = json!({ "name": "list_teams", "arguments": {} });
            let called = app.mcp("tools/call", params).await;
            let text = called.body["result"]["content"][0]["text"].clone();
            answers.push((listed, text));
        }
        assert_eq!(
            answers,
            [
                (vec![], Value::Null),
                (vec![json!("list_teams")], json!("[]")),
            ]
        );
    });
}

#[test]
fn the_tool_is_annotated_as_read_only() {
    run(async {
        let app = with_teams().await;
        assert_eq!(
            tools(&app).await[0]["annotations"]["readOnlyHint"],
            json!(true)
        );
    });
}

#[test]
fn the_description_says_what_practices_are_and_that_cancelled_ones_do_not_show() {
    run(async {
        let app = with_teams().await;
        let description = tools(&app).await[0]["description"].clone();
        let description = description.as_str().expect("a description");
        let said = [
            "practices are the regular weekly times",
            "a cancelled practice does not show",
        ];
        assert!(
            said.iter().all(|words| description.contains(words)),
            "{description}"
        );
    });
}

#[test]
fn no_phone_number_or_email_address_of_a_team_page_is_in_an_answer() {
    run(async {
        let site = Site::start().await;
        site.serve("/robots.txt", 200, "");
        site.serve("/our-teams", 200, include_str!("fixtures/team-list.html"));
        site.serve("/youth-red", 200, include_str!("fixtures/team-page.html"));
        let app = TestApp::new(tile_teams::module()).await;
        let admin = app.admin().await;
        let source = json!({
            "address": format!("{}/our-teams", site.address),
            "coach_headings": ["Coaches", "Leaders"],
            "other_headings": ["Contact"],
            "pause_ms": 0
        });
        app.send(&admin, "PUT", "/admin/source", source).await;
        app.command("admin@club.example", &["sync"]).await.unwrap();
        app.mcp_settings(true, true).await;
        app.grant_to_public("teams").await;
        let answer = list_teams(&app, json!({})).await.to_string();
        // The page was read: its coaches and practices are there
        for read in [
            "Anna Example",
            "Bertil Example",
            "Example Hall",
            "Sample Hall",
        ] {
            assert!(answer.contains(read), "{read} is not in {answer}");
        }
        for secret in ["070", "123 45", "765 43", "222 33", "@", "(at)"] {
            assert!(!answer.contains(secret), "{secret} is in {answer}");
        }
    });
}

#[test]
fn a_team_an_admin_removes_is_gone_from_get_teams_and_list_teams() {
    run(async {
        let app = with_teams().await;
        let admin = app.user("other@club.example").await;
        app.grant_to_user("teams-admin", "other@club.example").await;
        let id: i64 = sqlx::query_scalar("SELECT id FROM teams.team WHERE name = 'Östra flickor'")
            .fetch_one(app.db())
            .await
            .unwrap();
        let path = format!("/admin/teams/{id}");
        let removed = app.send(&admin, "DELETE", &path, json!({})).await;
        let seen = app.get(&app.anonymous(), "/teams").await.body;
        let seen: Vec<&Value> = seen["teams"]
            .as_array()
            .expect("teams")
            .iter()
            .map(|team| &team["name"])
            .collect();
        let left = json!("Äldre herrar");
        assert_eq!(
            (removed.status, seen, names(&app, json!({})).await),
            (204, vec![&left], vec![left.clone()])
        );
    });
}
