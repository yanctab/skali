//! `skali context crawl`, run like the program runs it, against a local site.

#[path = "support/site.rs"]
mod site;

use site::Site;
use skali_module_api::serde_json::Value;
use skali_testing::{json, run, TestApp};

const ADMIN: &str = "admin@club.example";

/// The module with a source at `site`, without a pause between requests.
async fn app_crawling(site: &Site) -> TestApp {
    let app = TestApp::new(tile_context::module()).await;
    let admin = app.admin().await;
    let mut source: Value = app.get(&admin, "/admin/source/defaults").await.body;
    source["start_url"] = json!(site.address);
    source["pause_ms"] = json!(0);
    let saved = app.send(&admin, "PUT", "/admin/source", source).await;
    assert_eq!(saved.status, 200);
    app
}

/// A page whose content element holds `text`.
fn page(text: &str) -> String {
    format!("<html><head><title>Page</title></head><body><div id=\"contentContainer\">{text}</div></body></html>")
}

#[test]
fn a_page_robots_txt_disallows_is_not_fetched() {
    run(async {
        let site = Site::start().await;
        site.serve("/robots.txt", 200, "User-agent: *\nDisallow: /closed");
        site.serve("/sida/1", 200, &page("<p>Open</p>"));
        let app = app_crawling(&site).await;
        app.command(ADMIN, &["crawl", "--page", "/closed/1", "--page", "/sida/1"])
            .await
            .unwrap();
        assert_eq!(site.requested(), ["/robots.txt", "/sida/1"]);
    });
}

#[test]
fn nothing_is_fetched_when_robots_txt_cannot_be_read() {
    run(async {
        let site = Site::start().await;
        site.serve("/robots.txt", 500, "");
        site.serve("/sida/1", 200, &page("<p>Open</p>"));
        let app = app_crawling(&site).await;
        let crawled = app.command(ADMIN, &["crawl", "--page", "/sida/1"]).await;
        assert_eq!(
            (crawled.is_err(), site.requested()),
            (true, vec!["/robots.txt".to_string()])
        );
    });
}
