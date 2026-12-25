//! The source routes, called through skali's real router.

use skali_module_api::serde_json::Value;
use skali_module_api::sqlx;
use skali_testing::{json, run, Caller, TestApp};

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
                "crawled_teams": 0,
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

#[test]
fn a_value_that_cannot_be_used_is_refused_with_its_reason() {
    run(async {
        let app = TestApp::new(tile_teams::module()).await;
        let admin = app.admin().await;
        let mut answers = Vec::new();
        for (setting, value) in [
            ("address", json!("")),
            ("address", json!("club.example/our-teams")),
            ("address", json!("ftp://club.example/our-teams")),
            ("address", json!("https://")),
            ("address", json!("https:club.example")),
            ("coach_headings", json!([])),
            ("coach_headings", json!(["  "])),
            ("other_headings", json!(["head coach:"])),
        ] {
            let mut source = edited();
            source[setting] = value;
            let answer = app.send(&admin, "PUT", SOURCE, source).await;
            answers.push((answer.status, answer.body["reason"].clone()));
        }
        let refused = |reason: &str| (400, json!(reason));
        let mut expected = vec![refused("address_invalid"); 5];
        expected.extend(vec![refused("coach_headings_empty"); 2]);
        expected.push(refused("heading_in_both"));
        assert_eq!(answers, expected);
    });
}

#[test]
fn spaces_around_values_and_blank_lines_are_removed() {
    run(async {
        let app = TestApp::new(tile_teams::module()).await;
        let admin = app.admin().await;
        let mut written = edited();
        written["address"] = json!("  https://club.example/our-teams ");
        written["coach_headings"] = json!([" Head coach ", "", "Coaches", "   "]);
        written["other_headings"] = json!(["", "Contact\r"]);
        let saved = app.send(&admin, "PUT", SOURCE, written).await;
        assert_eq!(saved.body, edited());
    });
}

#[test]
fn a_saved_source_keeps_its_own_headings_and_not_the_defaults() {
    run(async {
        let app = TestApp::new(tile_teams::module()).await;
        let admin = app.admin().await;
        let mut own = edited();
        own["other_headings"] = json!([]);
        app.send(&admin, "PUT", SOURCE, own.clone()).await;
        let answer = app.get(&admin, SOURCE).await;
        assert_eq!(answer.body["source"], own);
    });
}

#[test]
fn saving_the_source_is_audited() {
    run(async {
        let app = TestApp::new(tile_teams::module()).await;
        let admin = app.admin().await;
        app.send(&admin, "PUT", SOURCE, edited()).await;
        let audited: Vec<String> = sqlx::query_scalar(
            "SELECT u.email || ' ' || a.action FROM skali.audit_log a
             JOIN skali.users u ON u.id = a.actor_user_id",
        )
        .fetch_all(app.db())
        .await
        .unwrap();
        assert_eq!(audited, ["admin@club.example teams.source.updated"]);
    });
}

/// Whether the panel the caller gets has the tile.
async fn sees_the_tile(app: &TestApp, caller: &Caller) -> bool {
    let panel = app.panel(caller).await.body;
    panel.to_string().contains("\"teams-admin\"")
}

#[test]
fn a_user_without_the_permission_is_refused_both_routes_and_sees_no_tile() {
    run(async {
        let app = TestApp::new(tile_teams::module()).await;
        let admin = app.admin().await;
        let bob = app.user("bob@club.example").await;
        let refused = [
            app.get(&bob, SOURCE).await.status,
            app.send(&bob, "PUT", SOURCE, edited()).await.status,
        ];
        let seen = [
            sees_the_tile(&app, &admin).await,
            sees_the_tile(&app, &bob).await,
        ];
        assert_eq!((refused, seen), ([403, 403], [true, false]));
    });
}
