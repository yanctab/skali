//! The look of the weekend post, through skali's real router.

mod common;

use skali_module_api::serde_json::{json, Value};
use skali_testing::{run, TestApp};

const LOOK: &str = "/admin/weekend-post/look";

/// A look where everything of the basic fields differs from the default.
fn look() -> Value {
    json!({
        "area_left": 10, "area_top": 15.5, "area_width": 45, "area_height": 70,
        "font": "Oswald",
        "colour1": "#f4a582", "colour2": "#92c5de", "text_colour": "#fefefe",
        "team_prefixes": "F, D",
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
        let app = TestApp::new(tile_games::module()).await;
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
        let app = TestApp::new(tile_games::module()).await;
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
