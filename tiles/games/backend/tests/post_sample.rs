//! The sample of the weekend post, through skali's real router.

use skali_module_api::serde_json::json;
use skali_testing::{run, TestApp};

const SAMPLE: &str = "/weekend-post/sample";

#[test]
fn there_is_no_sample_before_one_is_saved() {
    run(async {
        let app = TestApp::new(tile_games::module()).await;
        let admin = app.admin().await;

        let answer = app.get(&admin, SAMPLE).await;

        assert_eq!(
            (answer.status, answer.body),
            (404, json!({ "reason": "not_found" }))
        );
    });
}
