//! The record of crawl runs, run like the program runs it, against a local site.

#[path = "support/site.rs"]
#[allow(dead_code)]
mod site;

use std::future::Future;
use std::io;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use site::{Site, SILENT};
use skali_module_api::serde_json::{self, Value};
use skali_module_api::sqlx;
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
    format!("<div id=\"contentContainer\">{text}</div>")
}

/// What `skali context status --json` says.
async fn status(app: &TestApp) -> Value {
    let said = app.command(ADMIN, &["status", "--json"]).await.unwrap();
    serde_json::from_str(&said).unwrap()
}

#[test]
fn a_run_records_who_started_it_how_it_went_and_what_it_counted() {
    run(async {
        let site = Site::start().await;
        site.serve("/robots.txt", 200, "");
        site.serve("/sida/1", 200, &page("<p>One</p>"));
        site.serve("/sida/2", 500, "");
        let app = app_crawling(&site).await;
        app.command(ADMIN, &["crawl", "--page", "/sida/1", "--page", "/sida/2"])
            .await
            .unwrap();
        let admin: i64 = sqlx::query_scalar("SELECT id FROM skali.users WHERE email = $1")
            .bind(ADMIN)
            .fetch_one(app.db())
            .await
            .unwrap();
        let mut last = status(&app).await["last_run"].clone();
        let run = last.as_object_mut().unwrap();
        let started = run.remove("started").unwrap();
        let ended = run.remove("ended").unwrap();
        assert!(started.as_str().unwrap() <= ended.as_str().unwrap());
        run.remove("id");
        assert_eq!(
            last,
            json!({
                "started_by": admin,
                "status": "done_with_errors",
                "new": 1,
                "changed": 0,
                "unchanged": 0,
                "removed": 0,
                "errors": ["/sida/2: the site answered 500"],
            })
        );
    });
}

#[test]
fn the_last_20_runs_are_kept() {
    run(async {
        let site = Site::start().await;
        site.serve("/robots.txt", 200, "");
        let app = app_crawling(&site).await;
        for _ in 0..21 {
            app.command(ADMIN, &["crawl", "--page", "/sida/1"])
                .await
                .unwrap();
        }
        let kept: (i64, i64) = sqlx::query_as("SELECT count(*), min(id) FROM context.run")
            .fetch_one(app.db())
            .await
            .unwrap();
        assert_eq!(kept, (20, 2));
    });
}

/// A site with one page, and one that is never answered.
async fn stalling_site() -> Site {
    let site = Site::start().await;
    site.serve("/robots.txt", 200, "");
    site.serve("/sida/1", 200, &page("<p>One</p>"));
    site.serve("/sida/2", SILENT, "");
    site
}

/// Crawls both pages and, while the run waits for the second, does `then`.
/// The run is then cut off, as by a restart.
async fn while_crawling<T>(app: &TestApp, site: &Site, then: impl Future<Output = T>) -> T {
    tokio::select! {
        ended = app.command(ADMIN, &["crawl", "--page", "/sida/1", "--page", "/sida/2"]) => {
            panic!("the crawl ended: {ended:?}")
        }
        done = async {
            while !site.requested().contains(&"/sida/2".to_string()) {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
            then.await
        } => done,
    }
}

#[test]
fn a_second_run_is_refused_while_one_is_going() {
    run(async {
        let site = stalling_site().await;
        let app = app_crawling(&site).await;
        let again = app.command(ADMIN, &["crawl", "--page", "/sida/1"]);
        let second = while_crawling(&app, &site, again).await;
        assert_eq!(second, Err("a crawl is already running".to_string()));
    });
}

#[test]
fn a_run_cut_off_by_a_restart_is_read_as_interrupted_and_its_pages_stay() {
    run(async {
        let site = stalling_site().await;
        let app = app_crawling(&site).await;
        let read = || async {
            let last = status(&app).await["last_run"].clone();
            (last["status"].clone(), last["new"].clone())
        };
        let going = while_crawling(&app, &site, read()).await;
        // The database notices a moment later that the run is gone
        let mut after = read().await;
        for _ in 0..100 {
            if after.0 != "running" {
                break;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
            after = read().await;
        }
        let pages: Vec<String> = sqlx::query_scalar("SELECT path FROM context.page")
            .fetch_all(app.db())
            .await
            .unwrap();
        assert_eq!(
            (going, after, pages),
            (
                (json!("running"), json!(1)),
                (json!("interrupted"), json!(1)),
                vec!["/sida/1".to_string()]
            )
        );
    });
}

#[test]
fn an_unreadable_robots_txt_fails_the_run_and_changes_nothing() {
    run(async {
        let site = Site::start().await;
        site.serve("/robots.txt", 200, "");
        site.serve("/sida/1", 200, &page("<p>One</p>"));
        let app = app_crawling(&site).await;
        app.command(ADMIN, &["crawl", "--page", "/sida/1"])
            .await
            .unwrap();
        let library = || async {
            let pages: Vec<(String, String, String)> = sqlx::query_as(
                "SELECT path, markdown, fetched::text FROM context.page ORDER BY path",
            )
            .fetch_all(app.db())
            .await
            .unwrap();
            pages
        };
        let before = library().await;
        site.serve("/robots.txt", 500, "");
        let said = app.command(ADMIN, &["crawl", "--all"]).await.unwrap_err();
        let last = status(&app).await["last_run"].clone();
        assert_eq!(
            (&last["status"], &last["errors"], library().await),
            (&json!("failed"), &json!([said]), before)
        );
    });
}

#[test]
fn status_shows_the_last_run_and_how_each_section_stands() {
    run(async {
        let site = Site::start().await;
        site.serve("/robots.txt", 200, "");
        for path in ["/sida/1", "/sida/2", "/lag"] {
            site.serve(path, 200, &page("<p>Text</p>"));
        }
        let app = app_crawling(&site).await;
        let admin = app.admin().await;
        let mut source = app.get(&admin, "/admin/source").await.body["source"].clone();
        source["sections"] = json!([
            {"name": "Fixed", "description": "", "patterns": ["/sida/*"], "interval": "7d"},
            {"name": "Teams", "description": "", "patterns": ["/lag"], "interval": "once"},
            {"name": "Calendars", "description": "", "patterns": ["/kalender"], "interval": "1d"},
        ]);
        app.send(&admin, "PUT", "/admin/source", source).await;
        app.command(
            ADMIN,
            &[
                "crawl", "--page", "/sida/1", "--page", "/sida/2", "--page", "/lag",
            ],
        )
        .await
        .unwrap();
        // Long past for `7d`, and no matter for `once`
        sqlx::query(
            "UPDATE context.page SET fetched = '2026-01-02 03:04:05Z'
             WHERE path IN ('/sida/1', '/lag')",
        )
        .execute(app.db())
        .await
        .unwrap();
        let shown = status(&app).await;
        assert_eq!(
            (&shown["last_run"]["status"], &shown["sections"]),
            (
                &json!("done"),
                &json!([
                    {"name": "Fixed", "pages": 2, "oldest_fetch": "2026-01-02T03:04:05Z", "due": 1},
                    {"name": "Teams", "pages": 1, "oldest_fetch": "2026-01-02T03:04:05Z", "due": 0},
                    {"name": "Calendars", "pages": 0, "oldest_fetch": null, "due": 0},
                ])
            )
        );
        let said = app.command(ADMIN, &["status"]).await.unwrap();
        let lines: Vec<&str> = said.lines().collect();
        assert!(lines[0].starts_with("last run: done, started "), "{said}");
        assert_eq!(
            lines[1..],
            [
                "3 new, 0 changed, 0 unchanged, 0 removed, 0 errors",
                "Fixed: 2 pages, oldest fetched 2026-01-02 03:04 UTC, 1 due",
                "Teams: 1 pages, oldest fetched 2026-01-02 03:04 UTC, 0 due",
                "Calendars: 0 pages, 0 due",
            ]
        );
    });
}

/// Gives the source a section fetched each day and one fetched each week.
async fn daily_and_weekly(app: &TestApp) {
    let admin = app.admin().await;
    let mut source = app.get(&admin, "/admin/source").await.body["source"].clone();
    source["sections"] = json!([
        {"name": "Calendars", "description": "", "patterns": ["/kalender"], "interval": "1d"},
        {"name": "Fixed", "description": "", "patterns": ["/sida/*"], "interval": "7d"},
    ]);
    let saved = app.send(&admin, "PUT", "/admin/source", source).await;
    assert_eq!(saved.status, 200);
}

/// A crawled library of one page of each section.
async fn daily_and_weekly_library() -> (Site, TestApp) {
    let site = Site::start().await;
    site.serve("/robots.txt", 200, "");
    site.serve("/kalender", 200, &page("<p>Dates</p>"));
    site.serve("/sida/1", 200, &page("<p>Fixed</p>"));
    let app = app_crawling(&site).await;
    daily_and_weekly(&app).await;
    app.command(
        ADMIN,
        &["crawl", "--page", "/kalender", "--page", "/sida/1"],
    )
    .await
    .unwrap();
    (site, app)
}

/// Makes it `ago` since every page was fetched.
async fn fetched_ago(app: &TestApp, ago: &str) {
    sqlx::query("UPDATE context.page SET fetched = now() - $1::interval")
        .bind(ago)
        .execute(app.db())
        .await
        .unwrap();
}

/// The pages a tick asked for, `robots.txt` left out.
async fn fetched_by_tick(app: &TestApp, site: &Site) -> Vec<String> {
    let before = site.requested().len();
    app.tick().await.unwrap();
    site.requested()
        .into_iter()
        .skip(before)
        .filter(|path| path != "/robots.txt")
        .collect()
}

#[test]
fn a_tick_crawls_only_the_pages_whose_interval_has_run_out() {
    run(async {
        let (site, app) = daily_and_weekly_library().await;
        fetched_ago(&app, "2 days").await;
        assert_eq!(fetched_by_tick(&app, &site).await, ["/kalender"]);
    });
}

#[test]
fn a_tick_with_no_source_does_nothing() {
    run(async {
        let app = TestApp::new(tile_context::module()).await;
        app.admin().await;
        let ticked = app.tick().await;
        assert_eq!(
            (ticked, status(&app).await["last_run"].clone()),
            (Ok(()), Value::Null)
        );
    });
}

#[test]
fn a_scheduled_run_is_the_systems_and_is_not_audited() {
    run(async {
        let (_site, app) = daily_and_weekly_library().await;
        let audited = || async {
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM skali.audit_log")
                .fetch_one(app.db())
                .await
                .unwrap()
        };
        let before = audited().await;
        fetched_ago(&app, "2 days").await;
        app.tick().await.unwrap();
        let last = status(&app).await["last_run"].clone();
        assert_eq!(
            (&last["status"], &last["started_by"], audited().await),
            (&json!("done"), &Value::Null, before)
        );
    });
}

#[test]
fn a_failed_scheduled_run_is_recorded_and_the_tick_succeeds() {
    run(async {
        let (site, app) = daily_and_weekly_library().await;
        site.serve("/robots.txt", 500, "");
        let ticked = app.tick().await;
        let last = status(&app).await["last_run"].clone();
        assert_eq!(
            (ticked, &last["status"], &last["started_by"]),
            (Ok(()), &json!("failed"), &Value::Null)
        );
    });
}

#[test]
fn a_tick_while_a_crawl_is_going_starts_no_second_one() {
    run(async {
        let site = stalling_site().await;
        let app = app_crawling(&site).await;
        let admin = app.admin().await;
        let ticked = while_crawling(&app, &site, async {
            let ticked = app.tick().await;
            let runs = app.get(&admin, "/admin/runs").await.body["runs"].clone();
            (ticked, runs.as_array().map(Vec::len))
        })
        .await;
        assert_eq!(ticked, (Ok(()), Some(1)));
    });
}

#[test]
fn a_daily_tick_a_little_earlier_than_the_last_still_fetches_the_daily_pages() {
    run(async {
        let (site, app) = daily_and_weekly_library().await;
        fetched_ago(&app, "23 hours 55 minutes").await;
        let due = status(&app).await["sections"][0]["due"].clone();
        assert_eq!(
            (due, fetched_by_tick(&app, &site).await),
            (json!(1), vec!["/kalender".to_string()])
        );
    });
}

/// The runs that are kept, the latest first.
async fn runs(app: &TestApp) -> Vec<Value> {
    let admin = app.admin().await;
    let runs = app.get(&admin, "/admin/runs").await.body["runs"].clone();
    runs.as_array().expect("a list of runs").clone()
}

/// The lines logged on this thread.
#[derive(Clone, Default)]
struct Logged(Arc<Mutex<Vec<u8>>>);

impl io::Write for Logged {
    fn write(&mut self, line: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(line);
        Ok(line.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn a_tick_with_nothing_due_logs_one_line_saying_so() {
    let logged = Logged::default();
    let writer = logged.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_writer(move || writer.clone())
        .finish();
    // On one thread, so that the lines are caught
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    runtime.block_on(async {
        let (_site, app) = daily_and_weekly_library().await;
        let _default = tracing::subscriber::set_default(subscriber);
        app.tick().await.unwrap();
    });
    let logged = String::from_utf8(logged.0.lock().unwrap().clone()).unwrap();
    let lines: Vec<&str> = logged.lines().collect();
    let said = lines.iter().filter(|line| line.contains("nothing was due"));
    assert_eq!(said.count(), 1, "{logged}");
}

#[test]
fn a_tick_with_nothing_due_records_no_run_and_status_shows_the_last_real_one() {
    run(async {
        let (_site, app) = daily_and_weekly_library().await;
        let before = (runs(&app).await, status(&app).await["last_run"].clone());
        app.tick().await.unwrap();
        let after = (runs(&app).await, status(&app).await["last_run"].clone());
        assert_eq!(after, before);
    });
}

/// Whether a tick records a run.
async fn tick_recorded(app: &TestApp) -> bool {
    let latest = runs(app).await[0]["id"].clone();
    app.tick().await.unwrap();
    runs(app).await[0]["id"] != latest
}

#[test]
fn a_tick_that_would_remove_a_page_robots_txt_now_disallows_is_a_run() {
    run(async {
        let (site, app) = daily_and_weekly_library().await;
        site.serve("/robots.txt", 200, "User-agent: *\nDisallow: /sida/");
        assert!(tick_recorded(&app).await);
    });
}

#[test]
fn a_tick_that_would_fetch_a_linked_page_not_yet_known_is_a_run() {
    run(async {
        let site = Site::start().await;
        site.serve("/robots.txt", 200, "");
        site.serve("/kalender", 200, &page("<a href=\"/sida/2\">Two</a>"));
        let app = app_crawling(&site).await;
        daily_and_weekly(&app).await;
        app.command(ADMIN, &["crawl", "--page", "/kalender"])
            .await
            .unwrap();
        assert!(tick_recorded(&app).await);
    });
}

#[test]
fn the_run_history_names_who_started_a_run_and_nobody_for_skali() {
    run(async {
        let site = Site::start().await;
        site.serve("/robots.txt", 200, "");
        site.serve("/sida/1", 200, &page("<p>One</p>"));
        let app = app_crawling(&site).await;
        app.tick().await.unwrap();
        app.command(ADMIN, &["crawl", "--page", "/sida/1"])
            .await
            .unwrap();
        let admin = app.admin().await;
        let runs = app.get(&admin, "/admin/runs").await.body["runs"].clone();
        let names: Vec<&Value> = runs
            .as_array()
            .expect("runs")
            .iter()
            .map(|run| &run["started_by_name"])
            .collect();
        assert_eq!(names, [&json!("admin"), &Value::Null]);
    });
}

#[test]
fn the_status_command_names_who_started_the_last_run() {
    run(async {
        let site = Site::start().await;
        site.serve("/robots.txt", 200, "");
        let app = app_crawling(&site).await;
        app.command(ADMIN, &["crawl", "--page", "/sida/1"])
            .await
            .unwrap();
        let said = app.command(ADMIN, &["status"]).await.unwrap();
        let first = said.lines().next().unwrap();
        assert!(first.ends_with(", by admin"), "{first}");
    });
}

#[test]
fn a_run_where_every_page_failed_is_a_failed_run_with_that_as_the_reason() {
    run(async {
        let site = Site::start().await;
        site.serve("/robots.txt", 200, "");
        site.serve("/sida/1", 500, "");
        let app = app_crawling(&site).await;
        let said = app.command(ADMIN, &["crawl", "--page", "/sida/1"]).await;
        let last = status(&app).await["last_run"].clone();
        assert_eq!(
            (said, &last["status"], &last["errors"]),
            (
                Err("every page failed".to_string()),
                &json!("failed"),
                &json!(["/sida/1: the site answered 500", "every page failed"])
            )
        );
    });
}

#[test]
fn a_run_where_some_pages_failed_and_the_rest_are_unchanged_is_done_with_errors() {
    run(async {
        let site = Site::start().await;
        site.serve("/robots.txt", 200, "");
        site.serve("/sida/1", 200, &page("<p>One</p>"));
        site.serve("/sida/2", 500, "");
        let app = app_crawling(&site).await;
        app.command(ADMIN, &["crawl", "--page", "/sida/1"])
            .await
            .unwrap();
        app.command(ADMIN, &["crawl", "--page", "/sida/1", "--page", "/sida/2"])
            .await
            .unwrap();
        let last = status(&app).await["last_run"].clone();
        assert_eq!(
            (&last["status"], &last["unchanged"]),
            (&json!("done_with_errors"), &json!(1))
        );
    });
}
