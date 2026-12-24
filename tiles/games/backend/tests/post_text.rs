//! The weekend post's templates and text, through skali's real router.

use chrono::{Datelike, NaiveDate};
use skali_module_api::serde_json::{json, Value};
use skali_testing::{run, TestApp};

const ADMIN: &str = "admin@club.example";
const SETTINGS: &str = "/admin/weekend-post/settings";
const RENDER: &str = "/weekend-post/render";

/// Next weekend's home games: P12 and F11, both on the Saturday. Answers the
/// Saturday and the ids of their rows.
async fn two_rows(app: &TestApp) -> (NaiveDate, Vec<String>) {
    let admin = app.admin().await;
    let weekend = app.get(&admin, "/weekend-post/weekend").await.body;
    let saturday: NaiveDate = weekend["saturday"].as_str().unwrap().parse().unwrap();
    let events: String = [("P12", "10", "North IF"), ("F11", "13", "South BK")]
        .map(|(team, hour, opponent)| {
            format!(
                "BEGIN:VEVENT\nUID:{team}\n\
                 SUMMARY:Match: Example Club - {opponent} // {team} Example Club\n\
                 DTSTART;TZID=Europe/Stockholm:{}T{hour}0000\nLOCATION:Sport Hall\nEND:VEVENT\n",
                saturday.format("%Y%m%d")
            )
        })
        .concat();
    let file = std::env::temp_dir().join(format!(
        "skali-post-text-{}-{:?}.ics",
        std::process::id(),
        std::thread::current().id()
    ));
    std::fs::write(&file, format!("BEGIN:VCALENDAR\n{events}END:VCALENDAR\n")).unwrap();
    let (half, short) = if saturday.month() <= 6 {
        ("spring", "VT")
    } else {
        ("autumn", "HT")
    };
    let year = saturday.year().to_string();
    let name = format!("{short}-{:02}", saturday.year() % 100);
    for command in [
        &["seasons", "add", "--half", half, "--year", &year][..],
        &[
            "seasons",
            "set-source",
            &name,
            "--url",
            "https://calendar.example/feed.ics",
            "--team-suffix",
            "Example Club",
        ],
        &["sync", &name, "--file", file.to_str().unwrap()],
    ] {
        app.command(ADMIN, command).await.unwrap();
    }
    std::fs::remove_file(file).unwrap();
    let venues = json!({ "home_venues": ["sport hall"] });
    app.send(&admin, "PUT", SETTINGS, venues).await;
    let post = app.get(&admin, "/weekend-post").await.body;
    let ids = post["days"][0]["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row: &Value| row["id"].as_str().unwrap().to_string())
        .collect();
    (saturday, ids)
}

#[test]
fn the_text_is_built_from_the_given_rows_with_the_stored_templates() {
    run(async {
        let app = TestApp::new(tile_games::module()).await;
        let (_, ids) = two_rows(&app).await;
        let admin = app.admin().await;
        let templates = json!({
            "post_template": "Games:\n{days}",
            "line_template": "{time} {team} v {opponent}",
            "day_template": "Home",
        });
        app.send(&admin, "PUT", SETTINGS, templates).await;

        let ticked = json!({ "rows": [ids[1]] });
        let answer = app.send(&admin, "POST", RENDER, ticked).await;

        assert_eq!(
            (answer.status, answer.body),
            (200, json!({ "text": "Games:\nHome\n13:00 F11 v South BK" }))
        );
    });
}

#[test]
fn a_template_with_an_unknown_placeholder_is_refused_and_a_saved_one_is_read_back() {
    run(async {
        let app = TestApp::new(tile_games::module()).await;
        let admin = app.admin().await;
        let save = |body| app.send(&admin, "PUT", SETTINGS, body);
        save(json!({ "home_venues": ["Sport Hall"] })).await;
        let saved = json!({
            "post_template": "Games:\n{days}",
            "line_template": "{time} {team} v {opponent}",
            "day_template": "{weekday} {day}",
        });
        assert_eq!(save(saved).await.status, 200);

        let mut refused = Vec::new();
        for template in ["post_template", "line_template", "day_template"] {
            let answer = save(json!({ template: "{score}" })).await;
            refused.push((answer.status, answer.body));
        }

        let reason = |reason| (400, json!({ "reason": reason }));
        assert_eq!(
            (refused, app.get(&admin, SETTINGS).await.body),
            (
                vec![
                    reason("post_placeholder_unknown"),
                    reason("line_placeholder_unknown"),
                    reason("day_placeholder_unknown"),
                ],
                json!({
                    "home_venues": ["Sport Hall"],
                    "post_template": "Games:\n{days}",
                    "line_template": "{time} {team} v {opponent}",
                    "day_template": "{weekday} {day}",
                })
            )
        );
    });
}

#[test]
fn an_id_that_is_not_among_next_weekends_rows_is_rows_changed() {
    run(async {
        let app = TestApp::new(tile_games::module()).await;
        let (_, ids) = two_rows(&app).await;
        let admin = app.admin().await;

        let ticked = json!({ "rows": [ids[0], "999999"] });
        let answer = app.send(&admin, "POST", RENDER, ticked).await;

        assert_eq!(
            (answer.status, answer.body),
            (409, json!({ "reason": "rows_changed" }))
        );
    });
}
