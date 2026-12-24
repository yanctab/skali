//! Crawl now, through skali's real router, against a local site.

#[path = "support/site.rs"]
#[allow(dead_code)]
mod site;

use std::time::Duration;

use site::{Site, SILENT};
use skali_module_api::serde_json::Value;
use skali_module_api::sqlx;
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
    (answer.status, answer.body)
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

#[test]
fn a_second_admin_reads_how_far_the_run_has_come() {
    run(async {
        let site = stalling_site().await;
        let (app, admin) = app_crawling(&site).await;
        let other = app.user("bob@club.example").await;
        app.grant_to_user("context-admin", "bob@club.example").await;
        crawl_now(&app, &admin, false).await;
        asked_for(&site, "/sida/1").await;
        let read = app.get(&other, "/admin/runs").await.body;
        let run = &read["runs"][0];
        assert!(
            read["now"].as_str() >= run["started"].as_str() && read["now"].is_string(),
            "{read}"
        );
        assert_eq!(
            run["progress"],
            json!({ "fetched": 1, "queue_left": 1, "current_page": "/sida/1" })
        );
    });
}

#[test]
fn crawl_now_is_refused_while_a_run_is_going() {
    run(async {
        let site = stalling_site().await;
        let (app, admin) = app_crawling(&site).await;
        crawl_now(&app, &admin, false).await;
        assert_eq!(
            crawl_now(&app, &admin, true).await,
            (409, json!({ "reason": "crawl_running" }))
        );
    });
}

#[test]
fn the_source_is_not_deleted_while_a_run_is_going() {
    run(async {
        let site = stalling_site().await;
        let (app, admin) = app_crawling(&site).await;
        crawl_now(&app, &admin, false).await;
        let refused = app.send(&admin, "DELETE", "/admin/source", json!({})).await;
        let kept = app.get(&admin, "/admin/source").await.body;
        assert_eq!(
            (refused.status, refused.body, kept["source"].is_object()),
            (409, json!({ "reason": "crawl_running" }), true)
        );
    });
}

#[test]
fn crawl_now_is_in_the_audit_log_with_the_user_who_pressed() {
    run(async {
        let site = stalling_site().await;
        let (app, admin) = app_crawling(&site).await;
        let (_, started) = crawl_now(&app, &admin, true).await;
        let audited: Vec<(String, String, String)> = sqlx::query_as(
            "SELECT u.email, a.details->>'run', a.details->>'all' FROM skali.audit_log a
             JOIN skali.users u ON u.id = a.actor_user_id
             WHERE a.action = 'context.crawl.started'",
        )
        .fetch_all(app.db())
        .await
        .unwrap();
        assert_eq!(
            audited,
            [(
                "admin@club.example".to_string(),
                started["run"].to_string(),
                "true".to_string()
            )]
        );
    });
}

#[test]
fn crawl_now_is_refused_before_there_is_a_source() {
    run(async {
        let app = TestApp::new(tile_context::module()).await;
        let admin = app.admin().await;
        assert_eq!(
            crawl_now(&app, &admin, false).await,
            (400, json!({ "reason": "no_source" }))
        );
    });
}

#[test]
fn the_history_has_each_run_with_how_it_ended_and_why() {
    run(async {
        let site = Site::start().await;
        site.serve("/robots.txt", 200, "");
        site.serve("/", 200, &page("<p>Start</p>"));
        let (app, admin) = app_crawling(&site).await;
        crawl_now(&app, &admin, false).await;
        ended(&app, &admin).await;
        site.serve("/robots.txt", 500, "");
        crawl_now(&app, &admin, false).await;
        ended(&app, &admin).await;
        let admin_id: i64 = sqlx::query_scalar("SELECT id FROM skali.users WHERE email = $1")
            .bind("admin@club.example")
            .fetch_one(app.db())
            .await
            .unwrap();
        let mut runs = app.get(&admin, "/admin/runs").await.body["runs"].clone();
        for run in runs.as_array_mut().unwrap() {
            let run = run.as_object_mut().unwrap();
            assert!(run.remove("started").unwrap().is_string());
            assert!(run.remove("ended").unwrap().is_string());
            run.remove("id");
        }
        assert_eq!(
            runs,
            json!([
                {
                    "started_by": admin_id, "started_by_name": "admin",
                    "status": "failed",
                    "new": 0, "changed": 0, "unchanged": 0, "removed": 0,
                    "errors": ["could not read robots.txt, nothing is fetched: the site answered 500"],
                },
                {
                    "started_by": admin_id, "started_by_name": "admin",
                    "status": "done",
                    "new": 1, "changed": 0, "unchanged": 0, "removed": 0,
                    "errors": [],
                },
            ])
        );
    });
}

#[test]
fn crawl_now_is_recorded_also_when_nothing_changed() {
    run(async {
        let site = Site::start().await;
        site.serve("/robots.txt", 200, "");
        let (app, admin) = app_crawling(&site).await;
        let mut recorded = Vec::new();
        for _ in 0..2 {
            let (_, started) = crawl_now(&app, &admin, false).await;
            let run = ended(&app, &admin).await;
            recorded.push((started["run"] == run["id"], run["status"].clone()));
        }
        assert_eq!(recorded, [(true, json!("done")), (true, json!("done"))]);
    });
}

/// Gives the source one section, of the start page and `/sida/*`, fetched
/// once only, without `/sida/closed`.
async fn once_only(app: &TestApp, admin: &Caller) {
    let mut source = app.get(admin, "/admin/source").await.body["source"].clone();
    source["sections"] = json!([
        {"name": "Fixed", "description": "", "patterns": ["/", "/sida/*"], "interval": "once"},
    ]);
    source["excludes"] = json!(["/sida/closed"]);
    let saved = app.send(admin, "PUT", "/admin/source", source).await;
    assert_eq!(saved.status, 200);
}

/// The pages left in the queue, as told while the run waits for `path`.
async fn queue_left_at(
    app: &TestApp,
    admin: &Caller,
    site: &Site,
    path: &str,
    all: bool,
) -> Value {
    crawl_now(app, admin, all).await;
    asked_for(site, path).await;
    latest(app, admin).await["progress"]["queue_left"].clone()
}

#[test]
fn the_queue_left_counts_no_page_outside_the_sections_or_excluded() {
    run(async {
        let site = Site::start().await;
        site.serve("/robots.txt", 200, "");
        let links: String = ["/sida/1", "/sida/2", "/elsewhere", "/sida/closed"]
            .map(|path| format!("<a href=\"{path}\">{path}</a> "))
            .concat();
        site.serve("/", 200, &page(&links));
        site.serve("/sida/1", SILENT, "");
        let (app, admin) = app_crawling(&site).await;
        once_only(&app, &admin).await;
        let left = queue_left_at(&app, &admin, &site, "/sida/1", false).await;
        assert_eq!(left, json!(1));
    });
}

/// A library with `/sida/1` in it, and a start page that is never answered.
async fn crawled_before_a_stall() -> (Site, TestApp, Caller) {
    let site = Site::start().await;
    site.serve("/robots.txt", 200, "");
    site.serve("/sida/1", 200, &page("<p>One</p>"));
    let (app, admin) = app_crawling(&site).await;
    once_only(&app, &admin).await;
    app.command("admin@club.example", &["crawl", "--page", "/sida/1"])
        .await
        .unwrap();
    site.serve("/", SILENT, "");
    (site, app, admin)
}

#[test]
fn the_queue_left_counts_no_page_that_is_not_due() {
    run(async {
        let (site, app, admin) = crawled_before_a_stall().await;
        let left = queue_left_at(&app, &admin, &site, "/", false).await;
        assert_eq!(left, json!(0));
    });
}

#[test]
fn the_queue_left_of_everything_counts_the_pages_that_are_not_due() {
    run(async {
        let (site, app, admin) = crawled_before_a_stall().await;
        let left = queue_left_at(&app, &admin, &site, "/", true).await;
        assert_eq!(left, json!(1));
    });
}
