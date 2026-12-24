//! `skali context search`, on a library crawled from a local site.

// The crawl tests use more of the site than these do
#[allow(dead_code)]
#[path = "support/site.rs"]
mod site;

use site::Site;
use skali_module_api::serde_json::{self, Value};
use skali_testing::{json, run, TestApp};

const ADMIN: &str = "admin@club.example";

/// A page with this title whose content element holds `text`.
fn page(title: &str, text: &str) -> String {
    format!("<html><head><title>{title}</title></head><body><div id=\"contentContainer\">{text}</div></body></html>")
}

/// A site with these pages at `/sida/1` and on, and a library crawled from
/// them.
async fn library_of(pages: &[(&str, &str)]) -> (Site, TestApp) {
    let site = Site::start().await;
    site.serve("/robots.txt", 200, "");
    let paths: Vec<String> = (1..=pages.len()).map(|n| format!("/sida/{n}")).collect();
    for (path, (title, text)) in paths.iter().zip(pages) {
        site.serve(path, 200, &page(title, text));
    }
    let app = TestApp::new(tile_context::module()).await;
    let admin = app.admin().await;
    let mut source: Value = app.get(&admin, "/admin/source/defaults").await.body;
    source["start_url"] = json!(site.address);
    source["pause_ms"] = json!(0);
    let saved = app.send(&admin, "PUT", "/admin/source", source).await;
    assert_eq!(saved.status, 200);
    for path in &paths {
        crawl(&app, path).await;
    }
    (site, app)
}

async fn crawl(app: &TestApp, path: &str) {
    app.command(ADMIN, &["crawl", "--page", path])
        .await
        .unwrap();
}

/// The hits of `skali context search ... --json`.
async fn hits(app: &TestApp, args: &[&str]) -> Vec<Value> {
    let line = [&["search"], args, &["--json"]].concat();
    let said = app.command(ADMIN, &line).await.unwrap();
    serde_json::from_str(&said).unwrap()
}

/// The title and heading path of each hit.
async fn found(app: &TestApp, args: &[&str]) -> Vec<Value> {
    hits(app, args)
        .await
        .iter()
        .map(|hit| json!([hit["title"], hit["heading_path"]]))
        .collect()
}

#[test]
fn a_hit_is_a_chunk_under_a_heading_with_the_pages_title_and_its_heading_path() {
    run(async {
        // The extractor puts headings one level down: h1 is `##`
        let (_site, app) = library_of(&[(
            "Members",
            "<p>Welcome</p><h1>Fees</h1><p>Money</p><h2>Juniors</h2><p>Bananas</p>\
             <h1>Kit</h1><p>Shirts</p>",
        )])
        .await;
        assert_eq!(
            [
                found(&app, &["welcome"]).await,
                found(&app, &["bananas"]).await,
                found(&app, &["shirts"]).await,
            ],
            [
                vec![json!(["Members", []])],
                vec![json!(["Members", ["Fees", "Juniors"]])],
                vec![json!(["Members", ["Kit"]])],
            ]
        );
    });
}

#[test]
fn a_pages_chunks_are_rewritten_when_it_changes() {
    run(async {
        let (site, app) = library_of(&[("Members", "<h1>Fees</h1><p>Bananas</p>")]).await;
        site.serve(
            "/sida/1",
            200,
            &page("Members", "<h1>Kit</h1><p>Shirts</p>"),
        );
        crawl(&app, "/sida/1").await;
        assert_eq!(
            (
                found(&app, &["bananas"]).await,
                found(&app, &["shirts"]).await
            ),
            (vec![], vec![json!(["Members", ["Kit"]])])
        );
    });
}

#[test]
fn a_page_that_is_gone_or_redirects_is_not_found() {
    run(async {
        let (site, app) = library_of(&[("One", "<p>Bananas</p>"), ("Two", "<p>Bananas</p>")]).await;
        site.serve("/sida/1", 404, "");
        site.serve("/sida/2", 302, "https://other.example/sida/2");
        crawl(&app, "/sida/1").await;
        crawl(&app, "/sida/2").await;
        assert_eq!(found(&app, &["bananas"]).await, Vec::<Value>::new());
    });
}

#[test]
fn swedish_word_forms_match() {
    run(async {
        let (_site, app) = library_of(&[("Members", "<p>Här står avgifterna för året.</p>")]).await;
        assert_eq!(found(&app, &["avgift"]).await, [json!(["Members", []])]);
    });
}

#[test]
fn a_match_in_a_title_or_heading_outranks_more_matches_in_a_body() {
    run(async {
        let (_site, app) = library_of(&[
            ("Fees", "<p>Money</p>"),
            ("One", "<h1>Fees</h1><p>Money</p>"),
            ("Two", "<p>Fees, fees and fees: all the fees.</p>"),
        ])
        .await;
        // The body is the newest, so only its rank puts it last
        let titles: Vec<Value> = hits(&app, &["fees"])
            .await
            .iter()
            .map(|hit| hit["title"].clone())
            .collect();
        assert_eq!(titles[2], "Two", "{titles:?}");
    });
}

#[test]
fn of_two_equal_matches_the_more_recently_changed_page_comes_first() {
    run(async {
        let (site, app) = library_of(&[("One", "<p>Bananas</p>"), ("Two", "<p>Bananas</p>")]).await;
        let newest_first = found(&app, &["bananas"]).await;
        // Changed in a part that the search does not look for
        site.serve("/sida/1", 200, &page("One", "<p>Bananas!</p>"));
        crawl(&app, "/sida/1").await;
        assert_eq!(
            [newest_first, found(&app, &["bananas"]).await],
            [
                [json!(["Two", []]), json!(["One", []])],
                [json!(["One", []]), json!(["Two", []])],
            ]
        );
    });
}
