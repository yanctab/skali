//! The weekend post's templates and text, through skali's real router.

mod common;

use common::{next_weekend, TWO};
use skali_module_api::serde_json::json;
use skali_testing::{run, TestApp};

const SETTINGS: &str = "/admin/weekend-post/settings";
const RENDER: &str = "/weekend-post/render";

#[test]
fn the_text_is_built_from_the_given_rows_with_the_stored_templates() {
    run(async {
        let app = TestApp::new(tile_calendar::module()).await;
        let (_, ids) = next_weekend(&app, &TWO).await;
        let admin = app.admin().await;
        let templates = json!({
            "post_template": "Games:\n{days}",
            "line_template": "{time} {team} v {opponent}",
            "day_template": "Home",
        });
        app.send(&admin, "PUT", SETTINGS, templates).await;

        let ticked = json!({ "rows": [ids[1]] });
        let answer = app.send(&admin, "POST", RENDER, ticked).await;

        let text = answer.body["text"].as_str();
        assert_eq!(
            (answer.status, text),
            (200, Some("Games:\nHome\n13:00 F11 v South BK"))
        );
    });
}

#[test]
fn a_template_left_out_of_a_save_follows_the_language() {
    run(async {
        let app = TestApp::new(tile_calendar::module()).await;
        let admin = app.admin().await;
        let change = json!({ "line_template": "{time} {team}" });
        app.send(&admin, "PUT", SETTINGS, change).await;
        let english = app.get(&admin, SETTINGS).await.body;
        app.set_language("sv").await;
        let swedish = app.get(&admin, SETTINGS).await.body;
        let read = |body: &skali_module_api::serde_json::Value| {
            (body["post_template"].clone(), body["line_template"].clone())
        };
        assert_eq!(
            [read(&english), read(&swedish)],
            [
                (
                    json!("🏀 This weekend's home games! 🏀\n\n{days}\n\nCome and cheer! 📣"),
                    json!("{time} {team}")
                ),
                (
                    json!("🏀 Helgens hemmamatcher! 🏀\n\n{days}\n\nKom och heja! 📣"),
                    json!("{time} {team}")
                ),
            ]
        );
    });
}

#[test]
fn a_template_with_an_unknown_placeholder_is_refused_and_a_saved_one_is_read_back() {
    run(async {
        let app = TestApp::new(tile_calendar::module()).await;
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
        let app = TestApp::new(tile_calendar::module()).await;
        let (_, ids) = next_weekend(&app, &TWO).await;
        let admin = app.admin().await;

        let ticked = json!({ "rows": [ids[0], "999999"] });
        let answer = app.send(&admin, "POST", RENDER, ticked).await;

        assert_eq!(
            (answer.status, answer.body),
            (409, json!({ "reason": "rows_changed" }))
        );
    });
}
