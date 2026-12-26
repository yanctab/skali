//! The sample of the weekend post, through skali's real router.

use skali_module_api::serde_json::json;
use skali_module_api::sqlx;
use skali_testing::{run, TestApp};

const BACKGROUND: &str = "/admin/weekend-post/background";
const SAMPLE: &str = "/weekend-post/sample";
const SAVE: &str = "/admin/weekend-post/sample";

/// A background of 320 by 240.
const PNG: &[u8] = include_bytes!("fixtures/background.png");

#[test]
fn there_is_no_sample_before_one_is_saved() {
    run(async {
        let app = TestApp::new(tile_calendar::module()).await;
        let admin = app.admin().await;

        let answer = app.get(&admin, SAMPLE).await;

        assert_eq!(
            (answer.status, answer.body),
            (404, json!({ "reason": "not_found" }))
        );
    });
}

#[test]
fn a_saved_sample_is_stored_as_a_png_and_answered() {
    run(async {
        let app = TestApp::new(tile_calendar::module()).await;
        let admin = app.admin().await;
        app.post_file(&admin, BACKGROUND, PNG.to_vec()).await;

        app.send(&admin, "POST", SAVE, json!({})).await;

        let answer = app.get(&admin, SAMPLE).await;
        let (bytes,): (Vec<u8>,) =
            sqlx::query_as("SELECT bytes FROM calendar.post_image WHERE kind = 'sample'")
                .fetch_one(app.db())
                .await
                .unwrap();
        assert_eq!(
            (answer.status, bytes.starts_with(b"\x89PNG\r\n\x1a\n")),
            (200, true)
        );
    });
}

#[test]
fn the_sample_follows_the_grants_and_saving_it_takes_configure() {
    run(async {
        let app = TestApp::new(tile_calendar::module()).await;
        let admin = app.admin().await;
        app.post_file(&admin, BACKGROUND, PNG.to_vec()).await;
        app.send(&admin, "POST", SAVE, json!({})).await;
        let anonymous = app.anonymous();
        let poster = app.user("poster@club.example").await;
        app.join("poster@club.example", "posters").await;
        app.grant_to_group("weekend-post", "posters").await;

        let before = app.get(&anonymous, SAMPLE).await.status;
        app.grant_to_public("weekend-post").await;
        let after = app.get(&anonymous, SAMPLE).await.status;
        let saving = app.send(&poster, "POST", SAVE, json!({})).await.status;

        assert_eq!((before, after, saving), (401, 200, 403));
    });
}

#[test]
fn saving_again_replaces_the_sample() {
    run(async {
        let app = TestApp::new(tile_calendar::module()).await;
        let admin = app.admin().await;
        app.post_file(&admin, BACKGROUND, PNG.to_vec()).await;
        app.send(&admin, "POST", SAVE, json!({})).await;

        let again = app.send(&admin, "POST", SAVE, json!({})).await.status;

        let (rows,): (i64,) =
            sqlx::query_as("SELECT count(*) FROM calendar.post_image WHERE kind = 'sample'")
                .fetch_one(app.db())
                .await
                .unwrap();
        assert_eq!((again, rows), (204, 1));
    });
}
