//! The source routes, called through skali's real router.

#[path = "support/library.rs"]
mod library;

use library::{crawl, library_of};
use skali_module_api::serde_json::Value;
use skali_module_api::sqlx;
use skali_testing::{json, run, Caller, TestApp};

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
                json!({ "source": null, "page_count": 0 }),
                vec![
                    (json!(["/sida/*"]), json!("7d")),
                    (json!(["/", "/lag", "/kontakt"]), json!("1d")),
                ]
            )
        );
    });
}

#[test]
fn the_sections_a_new_source_starts_with_are_in_the_language_in_force() {
    run(async {
        let app = TestApp::new(tile_context::module()).await;
        let admin = app.admin().await;
        let english = app.get(&admin, DEFAULTS).await.body;
        app.set_language("sv").await;
        let swedish = app.get(&admin, DEFAULTS).await.body;
        let written = |defaults: &Value| -> Vec<Value> {
            defaults["sections"]
                .as_array()
                .unwrap()
                .iter()
                .flat_map(|section| [section["name"].clone(), section["description"].clone()])
                .collect()
        };
        let unchanged: Vec<Value> = written(&swedish)
            .into_iter()
            .filter(|text| written(&english).contains(text))
            .collect();
        assert_eq!(unchanged, Vec::<Value>::new());
    });
}

#[test]
fn the_default_excludes_leave_out_people_news_dates_and_what_has_no_text() {
    run(async {
        let app = TestApp::new(tile_context::module()).await;
        let admin = app.admin().await;
        let defaults = app.get(&admin, DEFAULTS).await;
        assert_eq!(
            defaults.body["excludes"],
            json!([
                "/*/znvy*",
                "/znvy*",
                "/*/profil/*",
                "/kalender",
                "/*/kalender",
                "/*/kalender/*",
                "/*/statistik*",
                "/*/bildgalleri*",
                "*:*",
                "/*/aktivitet/*",
                "/*/truppen*",
                "/*/match/*",
                "/*/formular/*",
                "/nyheter",
                "/*/nyheter",
                "/*/nyheter/*",
                "/cookies",
                "/css/*",
                "/libs/*",
                "/features/*",
                "/js/*"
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
        "content_ids": ["content", "main-column"],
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
        assert_eq!(saved.body, json!({ "source": edited(), "page_count": 0 }));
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
            "content_ids",
            "cut_at",
            "remove",
        ]
        .map(|setting| saved[setting].clone());
        assert_eq!(
            settings,
            [
                json!(1500),
                json!(400),
                json!("skali-crawler/0.1.0 (+https://club.example)"),
                json!(["contentContainer", "siteCol"]),
                json!(["Skriv ut", "Tjäna pengar till föreningen", "Levererat av"]),
                json!(["×", "Redigera sidrubrik", "Spara", "Avbryt"]),
            ]
        );
    });
}

#[test]
fn a_value_that_cannot_be_used_is_refused_with_its_reason() {
    run(async {
        let app = TestApp::new(tile_context::module()).await;
        let admin = app.admin().await;
        let section = |name: &str, pattern: &str, interval: &str| json!({ "name": name, "description": "", "patterns": [pattern], "interval": interval });
        let mut reasons = Vec::new();
        for (setting, value) in [
            ("start_url", json!("ftp://club.example")),
            ("start_url", json!("https://")),
            ("other_urls", json!(["www.club.example"])),
            ("sections", json!([section("News", "nyheter", "1d")])),
            ("excludes", json!(["*.pdf"])),
            ("sections", json!([section("News", "/nyheter", "2d")])),
            ("sections", json!([section(" ", "/nyheter", "1d")])),
            (
                "sections",
                json!([section("News", "/a", "1d"), section(" News", "/b", "1d")]),
            ),
        ] {
            let mut source = edited();
            source[setting] = value;
            let answer = app.send(&admin, "PUT", SOURCE, source).await;
            reasons.push((answer.status, answer.body["reason"].clone()));
        }
        let stored = app.get(&admin, SOURCE).await.body;
        assert_eq!(
            (reasons, stored),
            (
                [
                    "start_url_invalid",
                    "start_url_invalid",
                    "other_url_invalid",
                    "pattern_invalid",
                    "pattern_invalid",
                    "interval_unknown",
                    "section_name_empty",
                    "section_name_twice",
                ]
                .map(|reason| (400, json!(reason)))
                .to_vec(),
                json!({ "source": null, "page_count": 0 })
            )
        );
    });
}

/// The form of the page sends a list as its lines, blank ones too.
#[test]
fn spaces_around_values_and_blank_lines_are_removed() {
    run(async {
        let app = TestApp::new(tile_context::module()).await;
        let admin = app.admin().await;
        let mut source = edited();
        source["start_url"] = json!(" https://club.example ");
        source["other_urls"] = json!(["http://www.club.example", ""]);
        source["excludes"] = json!(["", " /p12/truppen* ", "*:*"]);
        source["sections"][0]["patterns"] = json!(["/p12", "/p12/*", "  "]);
        source["content_ids"] = json!([" content ", "", "main-column"]);
        let saved = app.send(&admin, "PUT", SOURCE, source).await;
        assert_eq!(saved.body, edited());
    });
}

#[test]
fn saving_the_source_is_audited() {
    run(async {
        let app = TestApp::new(tile_context::module()).await;
        let admin = app.admin().await;
        app.send(&admin, "PUT", SOURCE, edited()).await;
        let audited: Vec<String> = sqlx::query_scalar(
            "SELECT u.email || ' ' || a.action FROM skali.audit_log a
             JOIN skali.users u ON u.id = a.actor_user_id",
        )
        .fetch_all(app.db())
        .await
        .unwrap();
        assert_eq!(audited, ["admin@club.example context.source.updated"]);
    });
}

/// A library of two pages, and a third path that was asked for and is gone.
async fn library_with_a_gone_page() -> (TestApp, Caller) {
    let (_site, app) = library_of(&[("Fees", "<p>100 kr</p>"), ("Rules", "<p>Be kind</p>")]).await;
    crawl(&app, "/sida/9").await;
    let admin = app.admin().await;
    (app, admin)
}

#[test]
fn the_source_says_how_many_pages_the_library_has() {
    run(async {
        let (app, admin) = library_with_a_gone_page().await;
        assert_eq!(app.get(&admin, SOURCE).await.body["page_count"], 2);
    });
}

/// The rows of each table that the source and its pages are kept in.
async fn kept(app: &TestApp) -> Vec<i64> {
    let mut rows = Vec::new();
    for table in ["source", "section", "exclude", "page", "chunk"] {
        let count = format!("SELECT count(*) FROM context.{table}");
        rows.push(
            sqlx::query_scalar(&count)
                .fetch_one(app.db())
                .await
                .unwrap(),
        );
    }
    rows
}

#[test]
fn deleting_leaves_nothing_of_the_source_or_its_pages() {
    run(async {
        let (app, admin) = library_with_a_gone_page().await;
        let deleted = app.send(&admin, "DELETE", SOURCE, json!({})).await;
        assert_eq!(
            (deleted.status, kept(&app).await),
            (204, vec![0, 0, 0, 0, 0])
        );
    });
}

#[test]
fn deleting_is_audited_with_the_user_and_the_page_count() {
    run(async {
        let (app, admin) = library_with_a_gone_page().await;
        app.send(&admin, "DELETE", SOURCE, json!({})).await;
        let audited: Vec<String> = sqlx::query_scalar(
            "SELECT u.email || ' ' || (a.details->>'pages') FROM skali.audit_log a
             JOIN skali.users u ON u.id = a.actor_user_id
             WHERE a.action = 'context.source.deleted'",
        )
        .fetch_all(app.db())
        .await
        .unwrap();
        assert_eq!(audited, ["admin@club.example 2"]);
    });
}

/// A source saved when it had a single content element id: the migrations
/// after that are applied to it.
#[test]
fn a_stored_single_content_id_becomes_a_list_and_the_old_default_gets_the_new_one() {
    run(async {
        let mut read = Vec::new();
        for id in ["content", "contentContainer"] {
            let mut module = tile_context::module();
            let later: Vec<_> = module
                .migrations
                .extract_if(.., |m| m.version > 7)
                .collect();
            let app = TestApp::new(module).await;
            let admin = app.admin().await;
            let mut sql = format!(
                "SET search_path TO context;
                 INSERT INTO source (start_url, other_urls, pause_ms, max_pages, user_agent,
                     content_id, cut_at, remove)
                 VALUES ('https://club.example', '{{}}', 0, 1, 'crawler', '{id}', '{{}}', '{{}}');"
            );
            for migration in later {
                sql.push_str(&migration.sql);
            }
            sql.push_str("; RESET search_path;");
            sqlx::raw_sql(&sql).execute(app.db()).await.unwrap();
            read.push(app.get(&admin, SOURCE).await.body["source"]["content_ids"].clone());
        }
        assert_eq!(
            read,
            [json!(["content"]), json!(["contentContainer", "siteCol"])]
        );
    });
}
