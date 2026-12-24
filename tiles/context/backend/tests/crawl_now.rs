//! Crawl now, through skali's real router, against a local site.

#[path = "support/site.rs"]
#[allow(dead_code)]
mod site;

use std::time::Duration;

use site::{Site, SILENT};
use skali_module_api::serde_json::Value;
use skali_testing::{json, run, Caller, TestApp};

/// The module with a source at `site`, without a pause between requests.
async fn app_crawling(site: &Site) -> (TestApp, Caller) {
    let app = TestApp::new(tile_context::module()).await;
    let admin = app.admin().await;
    let mut source: Value = app.get(&admin, "/admin/source/defaults").await.body;
    source["start_url"] = json!(site.address);
    source["pause_ms"] = json!(0);
    let saved = app.send(&admin, "PUT", "/admin/source", source).await;
    assert_eq!(saved.status, 200);
    (app, admin)
}

/// A page whose content element holds `text`.
fn page(text: &str) -> String {
    format!("<div id=\"contentContainer\">{text}</div>")
}

/// Presses Crawl now.
async fn crawl_now(app: &TestApp, caller: &Caller, all: bool) -> (u16, Value) {
    let answer = app
        .send(caller, "POST", "/admin/crawl", json!({ "all": all }))
        .await;
    (answer.status.into(), answer.body)
}

/// The latest run, as the tab reads it.
async fn latest(app: &TestApp, caller: &Caller) -> Value {
    app.get(caller, "/admin/runs").await.body["runs"][0].clone()
}

/// The latest run once it is no longer going.
async fn ended(app: &TestApp, caller: &Caller) -> Value {
    for _ in 0..500 {
        let run = latest(app, caller).await;
        if run["status"] != "running" {
            return run;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("the run does not end");
}

/// Waits for the site to be asked for `path`.
async fn asked_for(site: &Site, path: &str) {
    for _ in 0..500 {
        if site.requested().iter().any(|asked| asked == path) {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("{path} is not asked for");
}

/// A site with a start page that links to two pages, the first of which is
/// never answered.
async fn stalling_site() -> Site {
    let site = Site::start().await;
    site.serve("/robots.txt", 200, "");
    let links = "<a href=\"/sida/1\">One</a> <a href=\"/sida/2\">Two</a>";
    site.serve("/", 200, &page(links));
    site.serve("/sida/1", SILENT, "");
    site
}

#[test]
fn crawl_now_answers_while_the_run_is_still_going() {
    run(async {
        let site = stalling_site().await;
        let (app, admin) = app_crawling(&site).await;
        let (status, _) = crawl_now(&app, &admin, false).await;
        asked_for(&site, "/sida/1").await;
        assert_eq!(
            (status, latest(&app, &admin).await["status"].clone()),
            (202, json!("running"))
        );
    });
}

#[test]
fn the_run_goes_on_to_its_end_and_everything_fetches_pages_not_due() {
    run(async {
        let site = Site::start().await;
        site.serve("/robots.txt", 200, "");
        site.serve("/", 200, &page("<p>Start</p>"));
        let (app, admin) = app_crawling(&site).await;
        let mut counted = Vec::new();
        for all in [false, false, true] {
            crawl_now(&app, &admin, all).await;
            let run = ended(&app, &admin).await;
            counted.push((run["new"].clone(), run["unchanged"].clone()));
        }
        assert_eq!(
            counted,
            [
                (json!(1), json!(0)),
                (json!(0), json!(0)),
                (json!(0), json!(1))
            ]
        );
    });
}
