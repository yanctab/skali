//! The sample of the weekend post, through skali's real router.

use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use skali_module_api::serde_json::{json, Value};
use skali_module_api::sqlx;
use skali_testing::{run, TestApp};

const BACKGROUND: &str = "/admin/weekend-post/background";
const SAMPLE: &str = "/weekend-post/sample";
const SAVE: &str = "/admin/weekend-post/sample";

const LOOK: &str = "/admin/weekend-post/look";
const PREVIEW: &str = "/admin/weekend-post/preview";

/// A look that differs from the default one.
fn look() -> Value {
    json!({
        "area_left": 10, "area_top": 15, "area_width": 80, "area_height": 70,
        "font": "Oswald", "colour1": "#f4a582", "auto_adjust": false,
    })
}

/// The bytes of the stored sample.
async fn stored(app: &TestApp) -> Vec<u8> {
    sqlx::query_scalar("SELECT bytes FROM calendar.post_image WHERE kind = 'sample'")
        .fetch_one(app.db())
        .await
        .unwrap()
}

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

#[test]
fn saving_the_look_stores_a_sample_drawn_with_that_look() {
    run(async {
        let app = TestApp::new(tile_calendar::module()).await;
        let admin = app.admin().await;
        app.post_file(&admin, BACKGROUND, PNG.to_vec()).await;

        app.send(&admin, "PUT", LOOK, look()).await;

        let drawn = app.send(&admin, "POST", PREVIEW, look()).await;
        let drawn = STANDARD
            .decode(drawn.body["png_base64"].as_str().unwrap())
            .unwrap();
        assert!(stored(&app).await == drawn);
    });
}

#[test]
fn saving_the_look_with_no_background_keeps_the_old_sample_and_says_why() {
    run(async {
        let app = TestApp::new(tile_calendar::module()).await;
        let admin = app.admin().await;
        // A background cannot be taken away, so the old sample is put there
        sqlx::query(
            "INSERT INTO calendar.post_image (kind, bytes, content_type, size)
             VALUES ('sample', 'old', 'image/png', 3)",
        )
        .execute(app.db())
        .await
        .unwrap();

        let saved = app.send(&admin, "PUT", LOOK, look()).await;

        let read = app.get(&admin, LOOK).await;
        assert_eq!(
            (
                saved.status,
                saved.body["sample_refused"].clone(),
                read.body["font"].clone(),
                stored(&app).await
            ),
            (200, json!("no_background"), json!("Oswald"), b"old".to_vec())
        );
    });
}

#[test]
fn saving_a_look_that_does_not_fit_keeps_the_old_sample_and_says_why() {
    run(async {
        let app = TestApp::new(tile_calendar::module()).await;
        let admin = app.admin().await;
        app.post_file(&admin, BACKGROUND, PNG.to_vec()).await;
        app.send(&admin, "PUT", LOOK, look()).await;
        let old = stored(&app).await;
        let mut narrow = look();
        narrow["area_width"] = json!(1);

        let saved = app.send(&admin, "PUT", LOOK, narrow).await;

        let read = app.get(&admin, LOOK).await;
        assert_eq!(
            (
                saved.body["sample_refused"].clone(),
                read.body["area_width"].clone()
            ),
            (json!("row_too_wide_for_area"), json!(1))
        );
        assert!(stored(&app).await == old);
    });
}

#[test]
fn uploading_a_background_redraws_the_sample_of_a_saved_look() {
    run(async {
        let app = TestApp::new(tile_calendar::module()).await;
        let admin = app.admin().await;
        app.send(&admin, "PUT", LOOK, look()).await;

        app.post_file(&admin, BACKGROUND, PNG.to_vec()).await;

        assert_eq!(app.get(&admin, SAMPLE).await.status, 200);
    });
}

#[test]
fn uploading_a_background_with_no_saved_look_makes_no_sample() {
    run(async {
        let app = TestApp::new(tile_calendar::module()).await;
        let admin = app.admin().await;

        app.post_file(&admin, BACKGROUND, PNG.to_vec()).await;

        assert_eq!(app.get(&admin, SAMPLE).await.status, 404);
    });
}

#[test]
fn a_redraw_that_is_refused_does_not_fail_the_upload() {
    run(async {
        let app = TestApp::new(tile_calendar::module()).await;
        let admin = app.admin().await;
        let mut narrow = look();
        narrow["area_width"] = json!(1);
        app.send(&admin, "PUT", LOOK, narrow).await;

        let uploaded = app.post_file(&admin, BACKGROUND, PNG.to_vec()).await;

        assert_eq!(uploaded.status, 204);
    });
}
