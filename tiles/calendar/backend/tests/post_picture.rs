//! The weekend post's picture, through skali's real router.

mod common;

use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use common::{next_weekend, TWO};
use skali_module_api::serde_json::{json, Value};
use skali_testing::{record_logs, run};

const BACKGROUND: &str = "/admin/weekend-post/background";
const RENDER: &str = "/weekend-post/render";

/// A background of 320 by 240.
const PNG: &[u8] = include_bytes!("fixtures/background.png");

#[test]
fn the_answer_has_the_picture_as_a_png_of_the_backgrounds_size() {
    run(async {
        let app = common::calendar().await;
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
fn a_game_too_wide_for_the_area_is_named_in_place_of_the_picture() {
    run(async {
        let app = common::calendar().await;
        // Too wide for the right half at any size of the font
        let opponent = "Far ".repeat(60);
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
                text.contains("Far"),
                &body["png_base64"],
                &body["picture_refused"],
                &body["picture_refused_game"]
            ),
            (
                200,
                true,
                &json!(null),
                &json!("row_too_wide_for_area"),
                &json!(format!("Saturday 10:00 P12 – {}", opponent.trim()))
            )
        );
    });
}

#[test]
fn a_game_too_wide_is_named_with_a_swedish_day_where_that_is_chosen() {
    run(async {
        let app = common::calendar().await;
        app.set_language("sv").await;
        let opponent = "Far ".repeat(60);
        let (_, ids) = next_weekend(&app, &[("P12", "10", &opponent)]).await;
        let admin = app.admin().await;
        app.post_file(&admin, BACKGROUND, PNG.to_vec()).await;

        let answer = app
            .send(&admin, "POST", RENDER, json!({ "rows": ids }))
            .await;

        assert_eq!(
            answer.body["picture_refused_game"],
            format!("lördag kl. 10:00 P12 – {}", opponent.trim())
        );
    });
}

/// Why the picture of one game of these teams is refused, and the side.
async fn refused_side(team: &str, opponent: &str) -> (Value, Value) {
    let app = common::calendar().await;
    let (_, ids) = next_weekend(&app, &[(team, "10", opponent)]).await;
    let admin = app.admin().await;
    app.post_file(&admin, BACKGROUND, PNG.to_vec()).await;
    let answer = app
        .send(&admin, "POST", RENDER, json!({ "rows": ids }))
        .await;
    (
        answer.body["picture_refused"].clone(),
        answer.body["picture_refused_side"].clone(),
    )
}

#[test]
fn a_row_too_wide_says_whether_the_home_or_the_away_name_is_too_wide() {
    run(async {
        let long = "Far ".repeat(60);
        let long = long.trim();
        let too_wide = json!("row_too_wide_for_area");

        assert_eq!(
            (
                refused_side(long, "North IF").await,
                refused_side("P12", long).await
            ),
            ((too_wide.clone(), json!("home")), (too_wide, json!("away")))
        );
    });
}

#[test]
fn a_shorter_name_for_the_too_wide_side_is_drawn_and_written() {
    run(async {
        let app = common::calendar().await;
        let long = "Far ".repeat(60);
        let games = [("P12", "10", long.trim()), ("F11", "13", "South BK")];
        let (_, ids) = next_weekend(&app, &games).await;
        let admin = app.admin().await;
        app.post_file(&admin, BACKGROUND, PNG.to_vec()).await;
        let names = json!({ &ids[0]: { "away": "Far IF" }, &ids[1]: { "home": "Girls" } });

        let answer = app
            .send(
                &admin,
                "POST",
                RENDER,
                json!({ "rows": ids, "names": names }),
            )
            .await;

        let body = &answer.body;
        let text = body["text"].as_str().unwrap_or_default();
        assert_eq!(
            (
                body["png_base64"].is_string(),
                text.contains("P12 – Far IF"),
                text.contains("Girls – South BK"),
                text.contains("Far Far")
            ),
            (true, true, true, false),
            "{text}"
        );
    });
}

#[test]
fn the_shorter_names_are_not_stored() {
    run(async {
        let app = common::calendar().await;
        let (saturday, ids) = next_weekend(&app, &TWO).await;
        let admin = app.admin().await;
        let names = json!({ &ids[0]: { "home": "Shorter", "away": "Briefer" } });

        app.send(
            &admin,
            "POST",
            RENDER,
            json!({ "rows": ids, "names": names }),
        )
        .await;

        let post = app.get(&admin, "/weekend-post").await.body.to_string();
        let events = format!("/events?from={saturday}&to={saturday}");
        let events = app.get(&admin, &events).await.body.to_string();
        assert_eq!(
            [&post, &events].map(|kept| (
                kept.contains("P12"),
                kept.contains("North IF"),
                kept.contains("Shorter") || kept.contains("Briefer")
            )),
            [(true, true, false); 2]
        );
    });
}

#[test]
fn a_blank_or_long_name_or_one_for_a_row_not_in_the_post_is_refused() {
    run(async {
        let app = common::calendar().await;
        let (_, ids) = next_weekend(&app, &TWO).await;
        let admin = app.admin().await;
        let app = &app;
        let render = |rows: Vec<String>, names: Value| {
            let admin = &admin;
            async move {
                let body = json!({ "rows": rows, "names": names });
                let answer = app.send(admin, "POST", RENDER, body).await;
                (answer.status, answer.body["reason"].clone())
            }
        };
        let of = |name: &str| json!({ &ids[0]: { "away": name } });
        let invalid = (400, json!("name_invalid"));

        assert_eq!(
            (
                render(ids.clone(), of("  ")).await,
                render(ids.clone(), of(&"å".repeat(61))).await,
                render(ids.clone(), of(&"å".repeat(60))).await.0,
                render(vec![ids[1].clone()], of("North")).await,
            ),
            (
                invalid.clone(),
                invalid,
                200,
                (400, json!("name_row_not_in_post"))
            )
        );
    });
}

#[test]
fn too_many_games_of_usual_length_are_still_said_to_be_too_many() {
    run(async {
        let app = common::calendar().await;
        let (_, ids) = next_weekend(&app, &TWO).await;
        let admin = app.admin().await;
        app.post_file(&admin, BACKGROUND, PNG.to_vec()).await;
        // Room for one line or so, and as wide as the right half
        let look = json!({ "auto_adjust": false, "area_height": 5 });
        app.send(&admin, "PUT", "/admin/weekend-post/look", look)
            .await;

        let answer = app
            .send(&admin, "POST", RENDER, json!({ "rows": ids }))
            .await;

        assert_eq!(
            (
                &answer.body["picture_refused"],
                &answer.body["picture_refused_game"],
                &answer.body["picture_refused_side"]
            ),
            (
                &json!("too_many_games_for_area"),
                &json!(null),
                &json!(null)
            )
        );
    });
}

#[test]
fn without_a_background_there_is_no_picture_and_the_reason_is_given() {
    run(async {
        let app = common::calendar().await;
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

#[test]
fn a_background_that_cannot_be_decoded_gives_the_text_and_logs_why() {
    // On one thread, so that the lines are caught
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let (answer, logged) = runtime.block_on(async {
        let app = common::calendar().await;
        let (_, ids) = next_weekend(&app, &TWO).await;
        let admin = app.admin().await;
        // The header says PNG of 320 by 240, and the pixels are cut off
        app.post_file(&admin, BACKGROUND, PNG[..40].to_vec()).await;
        let logs = record_logs();
        let answer = app
            .send(&admin, "POST", RENDER, json!({ "rows": ids }))
            .await;
        (answer, logs.text())
    });

    let body = &answer.body;
    let text = body["text"].as_str().unwrap_or_default();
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
