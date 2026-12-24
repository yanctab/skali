//! A library crawled from a local site.

// The crawl tests use more of the site than a library's readers do
#[allow(dead_code)]
#[path = "site.rs"]
pub mod site;

use site::Site;
use skali_module_api::serde_json::Value;
use skali_testing::{json, TestApp};

pub const ADMIN: &str = "admin@club.example";

/// A page with this title whose content element holds `text`.
pub fn page(title: &str, text: &str) -> String {
    format!("<html><head><title>{title}</title></head><body><div class=\"pageTitle\">{title}</div><div id=\"contentContainer\">{text}</div></body></html>")
}

/// A site with these pages at `/sida/1` and on, and a library crawled from
/// them.
pub async fn library_of(pages: &[(&str, &str)]) -> (Site, TestApp) {
    let pages: Vec<String> = pages
        .iter()
        .map(|(title, text)| page(title, text))
        .collect();
    library_from(&pages).await
}

/// The same from the pages' whole HTML.
pub async fn library_from(pages: &[String]) -> (Site, TestApp) {
    let site = Site::start().await;
    site.serve("/robots.txt", 200, "");
    let paths: Vec<String> = (1..=pages.len()).map(|n| format!("/sida/{n}")).collect();
    for (path, html) in paths.iter().zip(pages) {
        site.serve(path, 200, html);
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

pub async fn crawl(app: &TestApp, path: &str) {
    app.command(ADMIN, &["crawl", "--page", path])
        .await
        .unwrap();
}
