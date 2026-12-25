//! The source routes, called through skali's real router.

use skali_module_api::serde_json::Value;
use skali_testing::{json, run, TestApp};

const SOURCE: &str = "/admin/source";

/// A source with every setting away from its default.
fn edited() -> Value {
    json!({
        "address": "https://club.example/our-teams",
        "coach_headings": ["Head coach", "Coaches"],
        "other_headings": ["Contact"],
        "pause_ms": 2500
    })
}

#[test]
fn an_admin_saves_every_setting_and_a_second_save_replaces_the_first() {
    run(async {
        let app = TestApp::new(tile_teams::module()).await;
        let admin = app.admin().await;
        app.send(&admin, "PUT", SOURCE, edited()).await;
        let first = app.get(&admin, SOURCE).await.body["source"].clone();
        let mut changed = edited();
        changed["address"] = json!("https://club.example/sections");
        changed["coach_headings"] = json!(["Trainers"]);
        app.send(&admin, "PUT", SOURCE, changed.clone()).await;
        let second = app.get(&admin, SOURCE).await.body["source"].clone();
        assert_eq!((first, second), (edited(), changed));
    });
}

#[test]
fn before_the_first_save_the_defaults_are_there_with_an_empty_address() {
    run(async {
        let app = TestApp::new(tile_teams::module()).await;
        let admin = app.admin().await;
        let answer = app.get(&admin, SOURCE).await;
        assert_eq!(
            answer.body,
            json!({
                "source": null,
                "defaults": {
                    "address": "",
                    "coach_headings": ["Tränare", "Assisterande tränare", "Coacher", "Ledare"],
                    "other_headings": ["Kontaktperson", "Administratör", "Information"],
                    "pause_ms": 1500
                }
            })
        );
    });
}
