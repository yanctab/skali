//! A source on a local site, and a crawled library of it.

use skali_module_api::serde_json::Value;
use skali_testing::{json, TestApp};

use crate::site::Site;

pub const ADMIN: &str = "admin@club.example";

/// The module with a source at `site`, without a pause between requests.
pub async fn app_crawling(site: &Site) -> TestApp {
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
pub fn page(text: &str) -> String {
    format!("<div id=\"contentContainer\">{text}</div>")
}

/// Gives the source a section fetched each day and one fetched each week.
pub async fn daily_and_weekly(app: &TestApp) {
    let admin = app.admin().await;
    let mut source = app.get(&admin, "/admin/source").await.body["source"].clone();
    source["sections"] = json!([
        {"name": "Contacts", "description": "", "patterns": ["/kontakt"], "interval": "1d"},
        {"name": "Fixed", "description": "", "patterns": ["/sida/*"], "interval": "7d"},
    ]);
    let saved = app.send(&admin, "PUT", "/admin/source", source).await;
    assert_eq!(saved.status, 200);
}

/// A crawled library of one page of each section.
pub async fn daily_and_weekly_library() -> (Site, TestApp) {
    let site = Site::start().await;
    site.serve("/robots.txt", 200, "");
    site.serve("/kontakt", 200, &page("<p>Contact</p>"));
    site.serve("/sida/1", 200, &page("<p>Fixed</p>"));
    let app = app_crawling(&site).await;
    daily_and_weekly(&app).await;
    app.command(ADMIN, &["crawl", "--page", "/kontakt", "--page", "/sida/1"])
        .await
        .unwrap();
    (site, app)
}
