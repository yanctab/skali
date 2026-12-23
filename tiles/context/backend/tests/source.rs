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
