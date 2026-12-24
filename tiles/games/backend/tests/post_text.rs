//! The weekend post's templates and text, through skali's real router.

use skali_module_api::serde_json::json;
use skali_testing::{run, TestApp};

const SETTINGS: &str = "/admin/weekend-post/settings";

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
