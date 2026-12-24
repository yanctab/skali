//! The background of the weekend post: uploaded by an admin, drawn on by
//! `post render`.

use skali_module_api::sqlx;
use skali_testing::{run, TestApp};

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
