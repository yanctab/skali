//! The weekend post's picture, through skali's real router.

mod common;

use std::io;
use std::sync::{Arc, Mutex};

use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use common::{next_weekend, TWO};
use skali_module_api::serde_json::json;
use skali_testing::{run, TestApp};

const BACKGROUND: &str = "/admin/weekend-post/background";
const RENDER: &str = "/weekend-post/render";

/// A background of 320 by 240.
const PNG: &[u8] = include_bytes!("fixtures/background.png");

#[test]
fn the_answer_has_the_picture_as_a_png_of_the_backgrounds_size() {
    run(async {
        let app = TestApp::new(tile_games::module()).await;
        let (_, ids) = next_weekend(&app, &TWO).await;
        let admin = app.admin().await;
        app.post_file(&admin, BACKGROUND, PNG.to_vec()).await;

        let answer = app
            .send(&admin, "POST", RENDER, json!({ "rows": ids }))
            .await;

        let png = STANDARD
            .decode(answer.body["png_base64"].as_str().unwrap_or_default())
            .unwrap();
        // Width and height are in the header, after the signature
        let number = |at: usize| {
            png.get(at..at + 4)
                .map(|bytes| u32::from_be_bytes(bytes.try_into().unwrap()))
        };
        assert_eq!(
            (
                png.starts_with(b"\x89PNG\r\n\x1a\n"),
                number(16),
                number(20)
            ),
            (true, Some(320), Some(240))
        );
    });
}

#[test]
fn a_list_too_long_for_the_area_gives_the_text_without_a_picture() {
    run(async {
        let app = TestApp::new(tile_games::module()).await;
        // Too wide for the right half at any size of the font
        let opponent = "North ".repeat(60);
        let (_, ids) = next_weekend(&app, &[("P12", "10", &opponent)]).await;
        let admin = app.admin().await;
        app.post_file(&admin, BACKGROUND, PNG.to_vec()).await;

        let answer = app
            .send(&admin, "POST", RENDER, json!({ "rows": ids }))
            .await;

        let body = &answer.body;
        let text = body["text"].as_str().unwrap_or_default();
        assert_eq!(
            (
                answer.status,
                text.contains("North"),
                &body["png_base64"],
                &body["picture_refused"]
            ),
            (200, true, &json!(null), &json!("too_many_games_for_area"))
        );
    });
}

#[test]
fn without_a_background_there_is_no_picture_and_the_reason_is_given() {
    run(async {
        let app = TestApp::new(tile_games::module()).await;
        let (_, ids) = next_weekend(&app, &TWO).await;
        let admin = app.admin().await;

        let answer = app
            .send(&admin, "POST", RENDER, json!({ "rows": ids }))
            .await;

        let body = &answer.body;
        assert_eq!(
            (answer.status, &body["png_base64"], &body["picture_refused"]),
            (200, &json!(null), &json!("no_background"))
        );
    });
}

/// Every log line of the thread.
#[derive(Clone, Default)]
struct Log(Arc<Mutex<Vec<u8>>>);

impl io::Write for Log {
    fn write(&mut self, line: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(line);
        Ok(line.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn a_background_that_cannot_be_decoded_gives_the_text_and_logs_why() {
    let log = Log::default();
    let writer = log.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_writer(move || writer.clone())
        .finish();
    // On one thread, so that the lines are caught
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let answer = runtime.block_on(async {
        let app = TestApp::new(tile_games::module()).await;
        let (_, ids) = next_weekend(&app, &TWO).await;
        let admin = app.admin().await;
        // The header says PNG of 320 by 240, and the pixels are cut off
        app.post_file(&admin, BACKGROUND, PNG[..40].to_vec()).await;
        let _default = tracing::subscriber::set_default(subscriber);
        app.send(&admin, "POST", RENDER, json!({ "rows": ids }))
            .await
    });

    let body = &answer.body;
    let text = body["text"].as_str().unwrap_or_default();
    let logged = String::from_utf8_lossy(&log.0.lock().unwrap()).into_owned();
    assert_eq!(
        (
            answer.status,
            text.contains("North"),
            &body["png_base64"],
            &body["picture_refused"],
            logged.contains("the background could not be decoded")
        ),
        (200, true, &json!(null), &json!("render_failed"), true)
    );
}
