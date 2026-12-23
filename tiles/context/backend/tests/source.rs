//! The source routes, called through skali's real router.

use skali_module_api::serde_json::Value;
use skali_testing::{json, run, TestApp};

const SOURCE: &str = "/admin/source";
const DEFAULTS: &str = "/admin/source/defaults";

#[test]
fn there_is_no_source_at_first_and_the_defaults_have_the_svenskalag_sections() {
    run(async {
        let app = TestApp::new(tile_context::module()).await;
        let admin = app.admin().await;
        let source = app.get(&admin, SOURCE).await;
        let defaults = app.get(&admin, DEFAULTS).await;
        let sections: Vec<(Value, Value)> = defaults.body["sections"]
            .as_array()
            .unwrap()
            .iter()
            .map(|section| (section["patterns"].clone(), section["interval"].clone()))
            .collect();
        assert_eq!(
            (source.body, sections),
            (
                json!({ "source": null }),
                vec![
                    (json!(["/*/nyheter/*"]), json!("30d")),
                    (json!(["/kalender", "/*/kalender"]), json!("1d")),
                    (json!(["/nyheter", "/*/nyheter"]), json!("1d")),
                    (json!(["/sida/*"]), json!("7d")),
                    (json!(["/", "/lag", "/kontakt"]), json!("1d")),
                ]
            )
        );
    });
}

#[test]
fn the_default_excludes_leave_out_the_pages_about_people_and_those_without_text() {
    run(async {
        let app = TestApp::new(tile_context::module()).await;
        let admin = app.admin().await;
        let defaults = app.get(&admin, DEFAULTS).await;
        assert_eq!(
            defaults.body["excludes"],
            json!([
                "/*/truppen*",
                "/*/spelare*",
                "/*/profil*",
                "/*/statistik*",
                "/*/bilder*",
                "/*/galleri*",
                "/*/kalender/*",
                "/*/match/*",
                "/*/matcher/*",
                "/*/aktivitet/*",
                "/formular/*",
                "/*/formular/*",
                "/cdn-cgi/*",
                "/cookies",
                "/juridik/cookies",
                "/css/*",
                "/js/*",
                "/libs/*",
                "/features/*",
                "*:*"
            ])
        );
    });
}

/// A source with every setting away from its default.
fn edited() -> Value {
    json!({
        "start_url": "https://club.example",
        "other_urls": ["http://www.club.example"],
        "sections": [{
            "name": "Under twelves",
            "description": "The pages of one team",
            "patterns": ["/p12", "/p12/*"],
            "interval": "once"
        }],
        "excludes": ["/p12/truppen*", "*:*"],
        "pause_ms": 2500,
        "max_pages": 50,
        "user_agent": "skali-crawler/0.1.0 (+https://club.example; web@club.example)",
        "content_id": "content",
        "cut_at": ["Print"],
        "remove": ["Share"]
    })
}

#[test]
fn an_admin_saves_every_setting_and_reads_it_back() {
    run(async {
        let app = TestApp::new(tile_context::module()).await;
        let admin = app.admin().await;
        app.send(&admin, "PUT", SOURCE, edited()).await;
        let saved = app.get(&admin, SOURCE).await;
        assert_eq!(saved.body, json!({ "source": edited() }));
    });
}

#[test]
fn a_new_source_has_the_default_pace_content_and_user_agent() {
    run(async {
        let app = TestApp::new(tile_context::module()).await;
        let admin = app.admin().await;
        let mut setup = app.get(&admin, DEFAULTS).await.body;
        setup["start_url"] = json!("https://club.example");
        let saved = app.send(&admin, "PUT", SOURCE, setup).await.body;
        let settings = [
            "pause_ms",
            "max_pages",
            "user_agent",
            "content_id",
            "cut_at",
        ]
        .map(|setting| saved[setting].clone());
        assert_eq!(
            settings,
            [
                json!(1500),
                json!(400),
                json!("skali-crawler/0.1.0 (+https://club.example)"),
                json!("contentContainer"),
                json!(["Skriv ut", "Levererat av"]),
            ]
        );
    });
}
