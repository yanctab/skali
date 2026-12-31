//! `skali context crawl`, run like the program runs it, against a local site.

#[path = "support/site.rs"]
mod site;

use site::Site;
use skali_module_api::serde_json::Value;
use skali_module_api::sqlx::{self, Row};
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
        app.command(
            ADMIN,
            &["crawl", "--page", "/closed/1", "--page", "/sida/1"],
        )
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

/// The stored text of `/sida/1` and when it changed. No route shows pages yet.
async fn stored(app: &TestApp) -> (String, String) {
    let row = sqlx::query(
        "SELECT markdown, changed::text AS changed FROM context.page WHERE path = '/sida/1'",
    )
    .fetch_one(app.db())
    .await
    .unwrap();
    (row.get("markdown"), row.get("changed"))
}

#[test]
fn a_page_is_stored_as_new_and_changed_moves_only_when_its_text_does() {
    run(async {
        let site = Site::start().await;
        site.serve("/robots.txt", 200, "");
        site.serve("/sida/1", 200, &page("<p>Fee 900</p>"));
        let app = app_crawling(&site).await;
        let crawl = ["crawl", "--page", "/sida/1"];
        let mut seen = Vec::new();
        for text in ["Fee 900", "Fee 900", "Fee 950"] {
            site.serve("/sida/1", 200, &page(&format!("<p>{text}</p>")));
            let said = app.command(ADMIN, &crawl).await.unwrap();
            seen.push((said, stored(&app).await));
        }
        let first = seen[0].1 .1.clone();
        let last = seen[2].1 .1.clone();
        assert!(last > first, "{last} is not after {first}");
        assert_eq!(
            seen,
            [
                (
                    "1 new, 0 changed, 0 unchanged, 0 removed, 0 errors".to_string(),
                    ("Fee 900".to_string(), first.clone())
                ),
                (
                    "0 new, 0 changed, 1 unchanged, 0 removed, 0 errors".to_string(),
                    ("Fee 900".to_string(), first)
                ),
                (
                    "0 new, 1 changed, 0 unchanged, 0 removed, 0 errors".to_string(),
                    ("Fee 950".to_string(), last)
                ),
            ]
        );
    });
}

#[test]
fn every_request_has_the_sources_user_agent_and_pages_wait_the_sources_pause() {
    run(async {
        let site = Site::start().await;
        site.serve("/robots.txt", 200, "");
        site.serve("/sida/1", 200, &page("<p>One</p>"));
        site.serve("/sida/2", 200, &page("<p>Two</p>"));
        let app = app_crawling(&site).await;
        let admin = app.admin().await;
        let mut source = app.get(&admin, "/admin/source").await.body["source"].clone();
        source["pause_ms"] = json!(200);
        source["user_agent"] = json!("example-crawler/1");
        app.send(&admin, "PUT", "/admin/source", source).await;
        let start = std::time::Instant::now();
        app.command(ADMIN, &["crawl", "--page", "/sida/1", "--page", "/sida/2"])
            .await
            .unwrap();
        assert_eq!(
            (site.agents(), start.elapsed().as_millis() >= 400),
            (vec!["example-crawler/1".to_string(); 3], true)
        );
    });
}

#[test]
fn a_user_without_context_configure_may_not_crawl() {
    run(async {
        let site = Site::start().await;
        let app = app_crawling(&site).await;
        app.user("bob@club.example").await;
        let crawled = app
            .command("bob@club.example", &["crawl", "--page", "/sida/1"])
            .await;
        assert_eq!(
            (crawled, site.requested()),
            (
                Err("bob@club.example may not run `context crawl`: \
                     it takes context.configure"
                    .to_string()),
                Vec::new()
            )
        );
    });
}

/// A page that links to each of `paths`.
fn linking(paths: &[&str]) -> String {
    let links: String = paths
        .iter()
        .map(|path| format!("<a href=\"{path}\">{path}</a> "))
        .collect();
    page(&links)
}

/// A site with an empty robots.txt and these pages, each linking on.
async fn site_of(pages: &[(&str, &[&str])]) -> Site {
    let site = Site::start().await;
    site.serve("/robots.txt", 200, "");
    for (path, links) in pages {
        site.serve(path, 200, &linking(links));
    }
    site
}

/// The paths a run asked for, `robots.txt` left out.
async fn fetched_by(app: &TestApp, site: &Site, args: &[&str]) -> Vec<String> {
    let before = site.requested().len();
    app.command(ADMIN, args).await.unwrap();
    site.requested()
        .into_iter()
        .skip(before)
        .filter(|path| path != "/robots.txt")
        .collect()
}

#[test]
fn a_crawl_follows_links_to_the_pages_of_a_section_that_no_exclude_leaves_out() {
    run(async {
        let site = site_of(&[
            (
                "/",
                &["/sida/1", "/elsewhere", "/x/truppen", "/x/nyheter/2"],
            ),
            ("/sida/1", &["/", "/sida/2"]),
            ("/sida/2", &[]),
            ("/elsewhere", &[]),
            ("/x/truppen", &[]),
            ("/x/nyheter/2", &[]),
        ])
        .await;
        let app = app_crawling(&site).await;
        assert_eq!(
            fetched_by(&app, &site, &["crawl"]).await,
            ["/", "/sida/1", "/sida/2"]
        );
    });
}

/// Makes every page of the library look fetched `days` earlier. Time is what
/// a test cannot wait for.
async fn pass_days(app: &TestApp, days: i32) {
    sqlx::query("UPDATE context.page SET fetched = fetched - make_interval(days => $1)")
        .bind(days)
        .execute(app.db())
        .await
        .unwrap();
}

/// Changes one setting of the saved source.
async fn set(app: &TestApp, key: &str, value: Value) {
    let admin = app.admin().await;
    let mut source = app.get(&admin, "/admin/source").await.body["source"].clone();
    source[key] = value;
    let saved = app.send(&admin, "PUT", "/admin/source", source).await;
    assert_eq!(saved.status, 200);
}

fn section(name: &str, patterns: &[&str], interval: &str) -> Value {
    json!({ "name": name, "description": "", "patterns": patterns, "interval": interval })
}

#[test]
fn a_page_is_fetched_again_only_when_its_sections_interval_has_run_out() {
    run(async {
        let site = site_of(&[
            ("/", &["/day", "/week", "/month", "/once"]),
            ("/day", &[]),
            ("/week", &[]),
            ("/month", &[]),
            ("/once", &[]),
        ])
        .await;
        let app = app_crawling(&site).await;
        set(
            &app,
            "sections",
            json!([
                section("Day", &["/", "/day"], "1d"),
                section("Week", &["/week"], "7d"),
                section("Month", &["/month"], "30d"),
                section("Once", &["/once"], "once"),
            ]),
        )
        .await;
        let mut runs = vec![fetched_by(&app, &site, &["crawl"]).await];
        runs.push(fetched_by(&app, &site, &["crawl"]).await);
        // Each fetch starts the page's interval anew
        for days in [2, 8, 31] {
            pass_days(&app, days).await;
            runs.push(fetched_by(&app, &site, &["crawl"]).await);
        }
        runs.push(fetched_by(&app, &site, &["crawl", "--all"]).await);
        assert_eq!(
            runs,
            [
                vec!["/", "/day", "/week", "/month", "/once"],
                vec![],
                vec!["/", "/day"],
                vec!["/", "/day", "/week"],
                vec!["/", "/day", "/month", "/week"],
                vec!["/", "/day", "/month", "/once", "/week"],
            ]
        );
    });
}

/// The paths of the pages the library holds. No route shows pages yet.
async fn library(app: &TestApp) -> Vec<String> {
    sqlx::query_scalar("SELECT path FROM context.page WHERE status = 'ok' ORDER BY path")
        .fetch_all(app.db())
        .await
        .unwrap()
}

#[test]
fn pages_that_are_gone_or_newly_excluded_leave_the_library() {
    run(async {
        let pages = ["/sida/1", "/sida/2", "/sida/3", "/sida/4"];
        let site = site_of(&[
            ("/", &pages),
            ("/sida/1", &[]),
            ("/sida/2", &[]),
            ("/sida/3", &[]),
            ("/sida/4", &[]),
        ])
        .await;
        let app = app_crawling(&site).await;
        app.command(ADMIN, &["crawl"]).await.unwrap();
        site.serve("/sida/1", 404, "");
        site.serve("/sida/2", 410, "");
        // A site in trouble is no reason to remove a page
        site.serve("/sida/4", 500, "");
        set(&app, "excludes", json!(["/sida/3"])).await;
        let said = app.command(ADMIN, &["crawl", "--all"]).await.unwrap();
        assert_eq!(
            (library(&app).await, said),
            (
                vec!["/".to_string(), "/sida/4".to_string()],
                "0 new, 0 changed, 1 unchanged, 3 removed, 1 errors\n\
                 error: /sida/4: the site answered 500"
                    .to_string()
            )
        );
    });
}

#[test]
fn a_redirect_is_remembered_and_its_target_fetched_instead() {
    run(async {
        let site = site_of(&[
            ("/", &["/sida/1", "/sida/3"]),
            ("/sida/1", &[]),
            ("/sida/2", &[]),
        ])
        .await;
        site.serve("/sida/3", 302, "https://other.example/sida/3");
        let app = app_crawling(&site).await;
        app.command(ADMIN, &["crawl"]).await.unwrap();
        site.serve("/sida/1", 301, &format!("{}/sida/2", site.address));
        pass_days(&app, 8).await;
        let moved = fetched_by(&app, &site, &["crawl"]).await;
        let after = fetched_by(&app, &site, &["crawl"]).await;
        assert_eq!(
            (moved, after, library(&app).await),
            (
                vec!["/", "/sida/1", "/sida/2", "/sida/3"]
                    .into_iter()
                    .map(str::to_string)
                    .collect(),
                Vec::new(),
                vec!["/".to_string(), "/sida/2".to_string()]
            )
        );
    });
}

#[test]
fn a_redirect_to_the_same_page_written_otherwise_is_followed() {
    run(async {
        let site = site_of(&[("/", &["/lag"]), ("/sida/1", &[])]).await;
        site.serve("/lag", 301, "/lag/");
        // A link within it is relative to the address it was found at
        site.serve("/lag/", 200, &linking(&["../sida/1"]));
        let app = app_crawling(&site).await;
        assert_eq!(
            fetched_by(&app, &site, &["crawl"]).await,
            ["/", "/lag", "/lag/", "/sida/1"]
        );
    });
}

#[test]
fn a_run_stops_at_the_page_limit_and_the_next_carries_on() {
    run(async {
        let site = site_of(&[
            ("/", &["/sida/1", "/sida/2", "/sida/3"]),
            ("/sida/1", &["/sida/4"]),
            ("/sida/2", &[]),
            ("/sida/3", &[]),
            ("/sida/4", &[]),
        ])
        .await;
        let app = app_crawling(&site).await;
        set(&app, "max_pages", json!(2)).await;
        let runs = [
            fetched_by(&app, &site, &["crawl"]).await,
            fetched_by(&app, &site, &["crawl", "--max", "1"]).await,
            fetched_by(&app, &site, &["crawl"]).await,
            fetched_by(&app, &site, &["crawl"]).await,
        ];
        assert_eq!(
            runs,
            [
                vec!["/", "/sida/1"],
                vec!["/sida/2"],
                vec!["/sida/3", "/sida/4"],
                vec![],
            ]
        );
    });
}

/// A library of the start page and two other pages.
async fn crawled_site() -> (Site, TestApp) {
    let site = site_of(&[
        ("/", &["/sida/1", "/kontakt"]),
        ("/sida/1", &[]),
        ("/kontakt", &[]),
    ])
    .await;
    let app = app_crawling(&site).await;
    app.command(ADMIN, &["crawl"]).await.unwrap();
    (site, app)
}

#[test]
fn a_dry_run_lists_what_would_be_fetched_and_fetches_nothing() {
    run(async {
        let (site, app) = crawled_site().await;
        // An excluded page stays too: a dry run changes nothing
        set(&app, "excludes", json!(["/kontakt"])).await;
        let before = site.requested();
        let said = app
            .command(ADMIN, &["crawl", "--all", "--dry-run"])
            .await
            .unwrap();
        assert_eq!(
            (said.as_str(), site.requested(), library(&app).await.len()),
            (
                "Team and start pages: /\nFixed pages: /sida/1\n2 pages would be fetched",
                before,
                3
            )
        );
    });
}

#[test]
fn a_run_for_a_section_fetches_only_its_pages() {
    run(async {
        let (site, app) = crawled_site().await;
        assert_eq!(
            fetched_by(&app, &site, &["crawl", "--all", "--section", "Fixed pages"]).await,
            ["/sida/1"]
        );
    });
}

#[test]
fn a_run_says_what_it_did_as_json() {
    run(async {
        let (_site, app) = crawled_site().await;
        let said = app
            .command(ADMIN, &["crawl", "--all", "--json"])
            .await
            .unwrap();
        assert_eq!(
            skali_module_api::serde_json::from_str::<Value>(&said).unwrap(),
            json!({
                "new": 0, "changed": 0, "unchanged": 3, "removed": 0,
                "errors": [], "limit_reached": false
            })
        );
    });
}

#[test]
fn a_page_robots_txt_newly_disallows_leaves_the_library() {
    run(async {
        let site = site_of(&[
            ("/", &["/sida/1", "/sida/2"]),
            ("/sida/1", &[]),
            ("/sida/2", &[]),
        ])
        .await;
        let app = app_crawling(&site).await;
        app.command(ADMIN, &["crawl"]).await.unwrap();
        site.serve("/robots.txt", 200, "User-agent: *\nDisallow: /sida/2");
        // Removed even though no page is due
        let said = app.command(ADMIN, &["crawl"]).await.unwrap();
        assert_eq!(
            (library(&app).await, said),
            (
                vec!["/".to_string(), "/sida/1".to_string()],
                "0 new, 0 changed, 0 unchanged, 1 removed, 0 errors".to_string()
            )
        );
    });
}

/// Two sites, of which the first is the source and redirects `/` to the
/// second.
async fn redirecting_start() -> (Site, Site, String) {
    let (site, other) = (site_of(&[]).await, site_of(&[("/", &[])]).await);
    let target = format!("{}/", other.address);
    site.serve("/", 301, &target);
    let reason = format!(
        "the start page leads to another site, {target}: use that as the start address, \
         or add it to the other addresses"
    );
    (site, other, reason)
}

#[test]
fn a_start_page_that_leads_to_another_site_fails_the_crawl_and_names_the_address() {
    run(async {
        let (site, _other, reason) = redirecting_start().await;
        let app = app_crawling(&site).await;
        let crawled = app.command(ADMIN, &["crawl"]).await;
        let admin = app.admin().await;
        let last = app.get(&admin, "/admin/runs").await.body["runs"][0].clone();
        assert_eq!(
            (crawled, last["status"].clone(), last["errors"].clone()),
            (Err(reason.clone()), json!("failed"), json!([reason]))
        );
    });
}

#[test]
fn after_the_start_address_moves_to_another_site_the_start_page_is_fetched_again() {
    run(async {
        let (site, other) = (site_of(&[("/", &[])]).await, site_of(&[("/", &[])]).await);
        let app = app_crawling(&site).await;
        fetched_by(&app, &site, &["crawl"]).await;
        set(&app, "start_url", json!(other.address)).await;
        assert_eq!(fetched_by(&app, &other, &["crawl"]).await, ["/"]);
    });
}

#[test]
fn a_change_of_only_the_path_or_a_slash_leaves_what_was_fetched_not_due() {
    run(async {
        let site = site_of(&[("/", &[])]).await;
        let app = app_crawling(&site).await;
        fetched_by(&app, &site, &["crawl"]).await;
        let mut asked = Vec::new();
        for path in ["/", "/start"] {
            set(&app, "start_url", json!(format!("{}{path}", site.address))).await;
            asked.extend(fetched_by(&app, &site, &["crawl"]).await);
        }
        assert_eq!(asked, Vec::<String>::new());
    });
}

#[test]
fn a_start_page_that_redirects_to_one_of_the_other_addresses_is_followed() {
    run(async {
        let (site, other) = (site_of(&[]).await, site_of(&[("/", &[])]).await);
        site.serve("/", 301, &format!("{}/", other.address));
        let app = app_crawling(&site).await;
        set(&app, "other_urls", json!([other.address])).await;
        let said = app.command(ADMIN, &["crawl"]).await;
        assert_eq!(
            said,
            Ok("1 new, 0 changed, 0 unchanged, 0 removed, 0 errors".to_string())
        );
    });
}

#[test]
fn links_on_the_page_a_redirected_start_page_lands_on_are_fetched_at_its_address() {
    run(async {
        let site = site_of(&[]).await;
        let other = site_of(&[
            ("/", &["/sida/om", "/kontakt"]),
            ("/sida/om", &[]),
            ("/kontakt", &[]),
        ])
        .await;
        site.serve("/", 301, &format!("{}/", other.address));
        let app = app_crawling(&site).await;
        set(&app, "other_urls", json!([other.address])).await;
        assert_eq!(
            fetched_by(&app, &other, &["crawl"]).await,
            ["/", "/sida/om", "/kontakt"]
        );
    });
}

#[test]
fn the_library_of_a_redirected_start_page_has_its_pages_and_the_run_is_done() {
    run(async {
        let site = site_of(&[]).await;
        let other = site_of(&[
            ("/", &["/sida/om", "/kontakt"]),
            ("/sida/om", &[]),
            ("/kontakt", &[]),
        ])
        .await;
        // Another host, not only another port
        let address = other.address.replace("127.0.0.1", "localhost");
        site.serve("/", 301, &format!("{address}/"));
        let app = app_crawling(&site).await;
        set(&app, "other_urls", json!([address])).await;
        app.command(ADMIN, &["crawl"]).await.unwrap();
        let admin = app.admin().await;
        let last = app.get(&admin, "/admin/runs").await.body["runs"][0].clone();
        assert_eq!(
            (library(&app).await, last["status"].clone()),
            (
                vec![
                    "/".to_string(),
                    "/kontakt".to_string(),
                    "/sida/om".to_string()
                ],
                json!("done")
            )
        );
    });
}

#[test]
fn a_page_that_is_named_is_asked_for_where_the_start_page_was_found() {
    run(async {
        let site = site_of(&[]).await;
        let other = site_of(&[("/", &["/sida/om"]), ("/sida/om", &[])]).await;
        site.serve("/", 301, &format!("{}/", other.address));
        let app = app_crawling(&site).await;
        set(&app, "other_urls", json!([other.address])).await;
        fetched_by(&app, &other, &["crawl"]).await;
        let asked = fetched_by(&app, &other, &["crawl", "--page", "/sida/om"]).await;
        assert_eq!(asked, ["/sida/om"]);
    });
}

#[test]
fn a_redirect_to_another_path_is_followed_at_the_address_it_names() {
    run(async {
        let site = site_of(&[]).await;
        let other = site_of(&[("/lag", &["/sida/om"]), ("/sida/om", &[])]).await;
        site.serve("/", 301, &format!("{}/lag", other.address));
        let app = app_crawling(&site).await;
        set(&app, "other_urls", json!([other.address])).await;
        assert_eq!(
            fetched_by(&app, &other, &["crawl"]).await,
            ["/lag", "/sida/om"]
        );
    });
}

#[test]
fn known_pages_move_with_the_start_address_to_another_of_the_addresses() {
    run(async {
        let pages: &[(&str, &[&str])] = &[("/", &[]), ("/sida/om", &[])];
        let (site, other) = (site_of(pages).await, site_of(pages).await);
        let app = app_crawling(&site).await;
        set(&app, "other_urls", json!([site.address, other.address])).await;
        // No page links to it, so only the start page says where the site is
        fetched_by(&app, &site, &["crawl", "--page", "/sida/om"]).await;
        fetched_by(&app, &site, &["crawl"]).await;
        set(&app, "start_url", json!(other.address)).await;
        assert_eq!(
            fetched_by(&app, &other, &["crawl", "--all"]).await,
            ["/", "/sida/om"]
        );
    });
}

#[test]
fn a_new_page_that_is_named_is_asked_for_where_the_start_page_redirects_to() {
    run(async {
        let site = site_of(&[]).await;
        let other = site_of(&[("/lag", &[]), ("/sida/om", &[])]).await;
        site.serve("/", 301, &format!("{}/lag", other.address));
        let app = app_crawling(&site).await;
        set(&app, "other_urls", json!([other.address])).await;
        fetched_by(&app, &other, &["crawl"]).await;
        let asked = fetched_by(&app, &other, &["crawl", "--page", "/sida/om"]).await;
        assert_eq!(asked, ["/sida/om"]);
    });
}

#[test]
fn a_redirect_to_another_site_from_another_page_than_the_start_page_fails_nothing() {
    run(async {
        let site = site_of(&[("/", &["/sida/1"])]).await;
        site.serve("/sida/1", 301, "https://elsewhere.example/sida/1");
        let app = app_crawling(&site).await;
        let said = app.command(ADMIN, &["crawl"]).await;
        assert_eq!(
            said,
            Ok("1 new, 0 changed, 0 unchanged, 0 removed, 0 errors".to_string())
        );
    });
}

#[test]
fn pages_of_the_old_site_are_kept_when_the_start_address_moves_to_a_site_that_leads_away() {
    run(async {
        let site = site_of(&[("/", &["/sida/1"]), ("/sida/1", &[])]).await;
        let app = app_crawling(&site).await;
        fetched_by(&app, &site, &["crawl"]).await;
        let (moved, _other, reason) = redirecting_start().await;
        set(&app, "start_url", json!(moved.address)).await;
        let crawled = app.command(ADMIN, &["crawl"]).await;
        let held: i64 = sqlx::query_scalar("SELECT count(*) FROM context.page WHERE status = 'ok'")
            .fetch_one(app.db())
            .await
            .unwrap();
        assert_eq!((crawled, held), (Err(reason), 2));
    });
}

#[test]
fn a_site_that_redirects_robots_txt_too_fails_the_crawl_with_the_address_to_use() {
    run(async {
        let (site, target) = (site_of(&[]).await, Site::start().await);
        let address = format!("{}/", target.address);
        site.serve("/robots.txt", 301, &format!("{address}robots.txt"));
        let app = app_crawling(&site).await;
        let crawled = app.command(ADMIN, &["crawl"]).await;
        assert_eq!(
            crawled,
            Err(format!(
                "the start page leads to another site, {address}: use that as the start \
                 address, or add it to the other addresses"
            ))
        );
    });
}

#[test]
fn a_robots_txt_that_redirects_to_one_of_the_other_addresses_is_read_there() {
    run(async {
        let (site, other) = (site_of(&[]).await, site_of(&[("/", &[])]).await);
        for path in ["/", "/robots.txt"] {
            site.serve(path, 301, &format!("{}{path}", other.address));
        }
        let app = app_crawling(&site).await;
        set(&app, "other_urls", json!([other.address])).await;
        let said = app.command(ADMIN, &["crawl"]).await;
        assert_eq!(
            said,
            Ok("1 new, 0 changed, 0 unchanged, 0 removed, 0 errors".to_string())
        );
    });
}
