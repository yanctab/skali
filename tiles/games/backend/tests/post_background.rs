//! The background of the weekend post: uploaded by an admin, drawn on by
//! `post render`.

use skali_module_api::sqlx;
use skali_testing::{json, run, TestApp};

const BACKGROUND: &str = "/admin/weekend-post/background";

const PNG: &[u8] = include_bytes!("fixtures/background.png");

#[test]
fn an_uploaded_png_jpeg_or_webp_is_stored_with_its_content_type() {
    run(async {
        let files: [(&str, &[u8]); 3] = [
            ("image/png", PNG),
            ("image/jpeg", include_bytes!("fixtures/background.jpg")),
            ("image/webp", include_bytes!("fixtures/background.webp")),
        ];

        for (content_type, bytes) in files {
            let app = TestApp::new(tile_games::module()).await;
            let admin = app.admin().await;

            let answer = app.post_file(&admin, BACKGROUND, bytes.to_vec()).await;

            let stored: (String, Vec<u8>) = sqlx::query_as(
                "SELECT content_type, bytes FROM games.post_image WHERE kind = 'background'",
            )
            .fetch_one(app.db())
            .await
            .unwrap();
            assert_eq!(
                (answer.status, stored),
                (
                    204,
                    (content_type.to_string(), bytes.to_vec())
                )
            );
        }
    });
}

#[test]
fn a_file_that_is_no_png_jpeg_or_webp_by_content_is_refused() {
    run(async {
        let app = TestApp::new(tile_games::module()).await;
        let admin = app.admin().await;
        let svg: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg"><script/></svg>"#;
        let renamed: &[u8] = b"#!/bin/sh\necho this is background.png";
        let riff: &[u8] = b"RIFF\x04\0\0\0WAVEsound";

        let mut answers = Vec::new();
        for bytes in [svg, renamed, riff, b""] {
            let answer = app.post_file(&admin, BACKGROUND, bytes.to_vec()).await;
            answers.push((answer.status, answer.body));
        }

        let refused = (415, json!({ "reason": "unsupported_image" }));
        assert_eq!(answers, vec![refused; 4]);
    });
}

#[test]
fn a_file_over_five_megabytes_is_refused() {
    run(async {
        let mut answers = Vec::new();
        // the largest allowed, one byte more, and more than any body may be
        for size in [5 * 1024 * 1024, 5 * 1024 * 1024 + 1, 7 * 1024 * 1024] {
            let mut bytes = PNG.to_vec();
            bytes.resize(size, 0);
            let app = TestApp::new(tile_games::module()).await;
            let admin = app.admin().await;
            let answer = app.post_file(&admin, BACKGROUND, bytes).await;
            answers.push((answer.status, answer.body));
        }

        let refused = (413, json!({ "reason": "image_too_large" }));
        assert_eq!(
            answers,
            [(204, json!(null)), refused.clone(), refused]
        );
    });
}

#[test]
fn a_second_upload_replaces_the_first() {
    run(async {
        let app = TestApp::new(tile_games::module()).await;
        let admin = app.admin().await;
        let jpeg: &[u8] = include_bytes!("fixtures/background.jpg");
        app.post_file(&admin, BACKGROUND, PNG.to_vec()).await;

        let answer = app.post_file(&admin, BACKGROUND, jpeg.to_vec()).await;

        let stored: Vec<(String, Vec<u8>)> =
            sqlx::query_as("SELECT content_type, bytes FROM games.post_image")
                .fetch_all(app.db())
                .await
                .unwrap();
        assert_eq!(
            (answer.status, stored),
            (204, vec![("image/jpeg".to_string(), jpeg.to_vec())])
        );
    });
}

#[test]
fn an_upload_is_put_in_the_audit_log_with_its_type_and_size() {
    run(async {
        let app = TestApp::new(tile_games::module()).await;
        let admin = app.admin().await;

        app.post_file(&admin, BACKGROUND, PNG.to_vec()).await;

        let details: Vec<String> = sqlx::query_scalar(
            "SELECT details::text FROM skali.audit_log
             WHERE action = 'games.post.background_set'",
        )
        .fetch_all(app.db())
        .await
        .unwrap();
        let expected = json!({ "content_type": "image/png", "size": PNG.len() });
        assert_eq!(details.len(), 1);
        assert_eq!(
            skali_module_api::serde_json::from_str::<skali_module_api::serde_json::Value>(
                &details[0]
            )
            .unwrap(),
            expected
        );
    });
}

#[test]
fn without_games_configure_an_upload_is_refused_and_there_is_no_background_before_one() {
    run(async {
        let app = TestApp::new(tile_games::module()).await;
        let admin = app.admin().await;
        let bob = app.user("bob@club.example").await;
        app.grant_to_user("weekend-post", "bob@club.example").await;

        let refused = app.post_file(&bob, BACKGROUND, PNG.to_vec()).await;
        let missing = app.get(&admin, BACKGROUND).await;

        assert_eq!((refused.status, missing.status), (403, 404));
    });
}
