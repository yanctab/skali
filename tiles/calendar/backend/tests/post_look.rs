//! The look of the weekend post, through skali's real router.

mod common;

use common::{next_weekend, TWO};

use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use skali_module_api::serde_json::{json, Value};
use skali_testing::{run, TestApp};

const LOOK: &str = "/admin/weekend-post/look";
const PREVIEW: &str = "/admin/weekend-post/preview";
const BACKGROUND: &str = "/admin/weekend-post/background";

/// A background of 320 by 240.
const PNG: &[u8] = include_bytes!("fixtures/background.png");

/// The PNG in a field of an answer, or nothing.
fn png(body: &Value) -> Vec<u8> {
    STANDARD
        .decode(body["png_base64"].as_str().unwrap_or_default())
        .unwrap()
}

/// A look where everything of the basic fields differs from the default.
fn look() -> Value {
    json!({
        "area_left": 10, "area_top": 15.5, "area_width": 45, "area_height": 70,
        "font": "Oswald",
        "colour1": "#f4a582", "colour2": "#92c5de", "text_colour": "#fefefe",
        "team_prefixes": "F, D",
        "auto_adjust": false,
    })
}

/// The fields of `answer` that `sent` has.
fn those_of(answer: &Value, sent: &Value) -> Value {
    sent.as_object()
        .unwrap()
        .keys()
        .map(|key| (key.clone(), answer[key].clone()))
        .collect()
}

#[test]
fn a_saved_look_is_read_back() {
    run(async {
        let app = TestApp::new(tile_calendar::module()).await;
        let admin = app.admin().await;

        let stored = app.send(&admin, "PUT", LOOK, look()).await;
        let read = app.get(&admin, LOOK).await;

        assert_eq!(
            (stored.status, those_of(&read.body, &look())),
            (200, look())
        );
    });
}

#[test]
fn the_panel_the_opponent_weight_and_the_rest_of_the_look_are_stored() {
    run(async {
        let app = TestApp::new(tile_calendar::module()).await;
        let admin = app.admin().await;
        let rest = json!({
            "panel_colour": "#102030", "panel_opacity": 60, "opponent_weight": "regular",
            "row_spacing": 150, "heading_size": 140, "date_weight": "semibold",
        });

        app.send(&admin, "PUT", LOOK, rest.clone()).await;
        let read = app.get(&admin, LOOK).await;

        assert_eq!(those_of(&read.body, &rest), rest);
    });
}

#[test]
fn a_value_that_is_not_valid_is_refused_naming_the_field() {
    run(async {
        let app = TestApp::new(tile_calendar::module()).await;
        let admin = app.admin().await;

        let mut refused = Vec::new();
        for (field, value) in [
            ("colour1", json!("red")),
            ("colour2", json!("#12345")),
            ("text_colour", json!("")),
            ("panel_colour", json!("black")),
            ("area_left", json!(-1)),
            ("area_width", json!(60)),
            ("area_height", json!("")),
            ("font", json!("Arial")),
            ("panel_opacity", json!(101)),
            ("opponent_weight", json!("heavy")),
            ("row_spacing", json!(80)),
            ("heading_size", json!(300)),
            ("date_weight", json!("light")),
        ] {
            let answer = app.send(&admin, "PUT", LOOK, json!({ field: value })).await;
            refused.push((answer.status, answer.body["reason"].clone()));
        }

        let expected = [
            "invalid_colour_colour1",
            "invalid_colour_colour2",
            "invalid_colour_text",
            "invalid_colour_panel",
            "area_out_of_bounds",
            "area_out_of_bounds",
            "area_out_of_bounds",
            "font_unknown",
            "panel_opacity_out_of_range",
            "opponent_weight_unknown",
            "row_spacing_out_of_range",
            "heading_size_out_of_range",
            "date_weight_unknown",
        ]
        .map(|reason| (400, json!(reason)));
        assert_eq!(refused, expected);
    });
}

#[test]
fn the_preview_draws_the_unsaved_look_as_a_png() {
    run(async {
        let app = TestApp::new(tile_calendar::module()).await;
        let admin = app.admin().await;
        app.post_file(&admin, BACKGROUND, PNG.to_vec()).await;

        let plain = app.send(&admin, "POST", PREVIEW, json!({})).await;
        let changed = app.send(&admin, "POST", PREVIEW, look()).await;

        let (plain, changed) = (png(&plain.body), png(&changed.body));
        assert_eq!(
            (
                plain.starts_with(b"\x89PNG\r\n\x1a\n"),
                changed.starts_with(b"\x89PNG\r\n\x1a\n"),
                plain != changed
            ),
            (true, true, true)
        );
    });
}

#[test]
fn the_saved_look_is_what_render_draws_on_the_page_and_the_command_line() {
    run(async {
        let app = TestApp::new(tile_calendar::module()).await;
        let (_, ids) = next_weekend(&app, &TWO).await;
        let admin = app.admin().await;
        app.post_file(&admin, BACKGROUND, PNG.to_vec()).await;
        let out = std::env::temp_dir().join(format!("skali-post-look-{}.png", std::process::id()));
        let command = ["post", "render", "--out", out.to_str().unwrap()];
        let flags = [
            "--area",
            "10,15.5,45,70",
            "--font",
            "Oswald",
            "--colour1",
            "#f4a582",
            "--colour2",
            "#92c5de",
            "--text-colour",
            "#fefefe",
            "--prefixes",
            "F, D",
        ];
        let drawn = |arguments: Vec<&'static str>| {
            let (app, out) = (&app, &out);
            let mut command = command.to_vec();
            command.extend(arguments);
            async move {
                app.command("admin@club.example", &command).await.unwrap();
                std::fs::read(out).unwrap()
            }
        };

        app.send(&admin, "PUT", LOOK, json!({ "auto_adjust": false }))
            .await;
        let flagged = drawn(flags.to_vec()).await;
        app.send(&admin, "PUT", LOOK, look()).await;
        let saved = drawn(Vec::new()).await;
        let answer = app
            .send(
                &admin,
                "POST",
                "/weekend-post/render",
                json!({ "rows": ids }),
            )
            .await;
        std::fs::remove_file(&out).unwrap();

        assert_eq!(
            (saved == flagged, png(&answer.body) == flagged),
            (true, true)
        );
    });
}

#[test]
fn auto_adjust_is_on_in_a_new_look_and_is_stored() {
    run(async {
        let app = TestApp::new(tile_calendar::module()).await;
        let admin = app.admin().await;

        let new = app.get(&admin, LOOK).await;
        app.send(&admin, "PUT", LOOK, json!({ "auto_adjust": false }))
            .await;
        let read = app.get(&admin, LOOK).await;

        assert_eq!(
            (&new.body["auto_adjust"], &read.body["auto_adjust"]),
            (&json!(true), &json!(false))
        );
    });
}

#[test]
fn with_auto_adjust_the_stored_area_sizes_and_weights_are_not_used() {
    run(async {
        let app = TestApp::new(tile_calendar::module()).await;
        let (_, ids) = next_weekend(&app, &TWO).await;
        let admin = app.admin().await;
        app.post_file(&admin, BACKGROUND, PNG.to_vec()).await;
        let other = json!({
            "area_left": 0, "area_top": 0, "area_width": 60, "area_height": 90,
            "row_spacing": 220, "heading_size": 180,
            "opponent_weight": "bold", "date_weight": "semibold",
        });
        let drawn = |look: Value| {
            let (app, admin, ids) = (&app, &admin, &ids);
            async move {
                let preview = app.send(admin, "POST", PREVIEW, look.clone()).await;
                app.send(admin, "PUT", LOOK, look).await;
                let rows = json!({ "rows": ids });
                let real = app.send(admin, "POST", "/weekend-post/render", rows).await;
                (png(&preview.body), png(&real.body))
            }
        };

        let standard = drawn(json!({})).await;
        let changed = drawn(other).await;

        assert!(!standard.0.is_empty() && !standard.1.is_empty());
        assert!(standard == changed, "the stored values were used");
    });
}

#[test]
fn the_preview_takes_1_to_12_made_up_games_and_refuses_another_number() {
    run(async {
        let app = TestApp::new(tile_calendar::module()).await;
        let admin = app.admin().await;
        app.post_file(&admin, BACKGROUND, PNG.to_vec()).await;

        let mut pictures = Vec::new();
        for games in [json!(1), json!(12)] {
            let body = json!({ "games": games });
            pictures.push(png(&app.send(&admin, "POST", PREVIEW, body).await.body));
        }
        let mut refused = Vec::new();
        for games in [json!(0), json!(13), json!(-1), json!(2.5), json!("six")] {
            let body = json!({ "games": games });
            let answer = app.send(&admin, "POST", PREVIEW, body).await;
            refused.push((answer.status, answer.body["reason"].clone()));
        }

        assert!(pictures[0] != pictures[1] && pictures.iter().all(|png| !png.is_empty()));
        assert_eq!(refused, vec![(400, json!("games_out_of_range")); 5]);
    });
}
