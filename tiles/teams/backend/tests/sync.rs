//! `skali teams sync` against a local site.

#[path = "support/site.rs"]
#[allow(dead_code)]
mod site;

use std::future::Future;
use std::time::Duration;

use site::{Site, SILENT};
use skali_module_api::serde_json::{self, Value};
use skali_module_api::sqlx;
use skali_testing::{json, record_logs, run, TestApp};
use tile_teams::history;

const ADMIN: &str = "admin@club.example";

/// A list of teams under several headings, one of them linked twice.
const LIST: &str = include_str!("fixtures/team-list.html");

/// The pages of the teams of [`LIST`], in its order.
const PAGES: [&str; 4] = ["/youth-red", "/youth-blue", "/seniors", "/walking"];

/// A team page with coaches, their contact details, a contact person and
/// news that names players.
const TEAM_PAGE: &str = include_str!("fixtures/team-page.html");

/// Saves a source with its list at `address`, without a pause between
/// requests.
async fn set_address(app: &TestApp, address: &str) {
    let admin = app.admin().await;
    let source = json!({
        "address": address,
        "coach_headings": ["Coaches", "Leaders"],
        "other_headings": ["Contact"],
        "pause_ms": 0
    });
    let saved = app.send(&admin, "PUT", "/admin/source", source).await;
    assert_eq!(saved.status, 200);
}

/// A site with this team list at `/our-teams`, and a module set up to read
/// it.
async fn club(list: &str) -> (Site, TestApp) {
    let site = Site::start().await;
    site.serve("/robots.txt", 200, "");
    site.serve("/our-teams", 200, list);
    serve_coaches(&site, &PAGES);
    serve_coaches(&site, &["/b"]);
    let app = TestApp::new(tile_teams::module()).await;
    set_address(&app, &format!("{}/our-teams", site.address)).await;
    (site, app)
}

/// Whether a line of a report is about a coach's user.
fn about_users(line: &str) -> bool {
    let starts = [
        "coach without user: ",
        "linked: ",
        "would link: ",
        "not linked: ",
    ];
    starts.iter().any(|start| line.starts_with(start))
}

/// A sync's report, without the lines on coaches without a user, which have
/// tests of their own.
async fn sync(app: &TestApp) -> Result<String, String> {
    let said = app.command(ADMIN, &["sync"]).await?;
    let lines = said.lines();
    let kept = lines.filter(|line| !about_users(line));
    Ok(kept.collect::<Vec<_>>().join("\n"))
}

/// The name, group and path of each stored team, in the order of the list.
async fn stored(app: &TestApp) -> Vec<(String, String, String)> {
    sqlx::query_as("SELECT name, group_heading, source_ref FROM teams.team ORDER BY position, id")
        .fetch_all(app.db())
        .await
        .unwrap()
}

fn team(name: &str, group: &str, path: &str) -> (String, String, String) {
    (name.to_string(), group.to_string(), path.to_string())
}

#[test]
fn a_sync_stores_every_team_on_the_list_with_its_group_and_path() {
    run(async {
        let (_site, app) = club(LIST).await;
        sync(&app).await.unwrap();
        assert_eq!(
            stored(&app).await,
            [
                team("Youth Red", "Youth", "/youth-red"),
                team("Youth Blue", "Youth", "/youth-blue"),
                team("Seniors Åsa & Co", "Seniors", "/seniors"),
                team("Walking group", "", "/walking"),
            ]
        );
    });
}

/// A list page with a menu and these items in one panel.
fn list_of(items: &[(&str, &str)]) -> String {
    let items: String = items
        .iter()
        .map(|(href, name)| {
            format!(
                "<div class=\"list-group-item\"><a href=\"{href}\" class=\"ListLinkGrey\">\
                 <b>{name}</b> <span class=\"sz14\"></span></a></div>"
            )
        })
        .collect();
    format!(
        "<ul class=\"nav\"><li><a href=\"/menu-team\">Menu team</a></li></ul>\
         <div class=\"panel panel-default\"><div class=\"panel-heading\">Youth</div>\
         <div class=\"panel-collapse\"><div class=\"list-group\">{items}</div></div></div>"
    )
}

#[test]
fn links_that_are_no_teams_are_not_imported() {
    run(async {
        let (_site, app) = club(&list_of(&[
            ("/youth-red", "Youth Red"),
            ("/youth-red/profil/1", "Anna Example"),
            ("/youth-red/formular/2", "Sign up"),
            ("https://other.example/youth-red-2", "Friends"),
            ("mailto:club@club.example", "Mail"),
        ]))
        .await;
        sync(&app).await.unwrap();
        assert_eq!(
            stored(&app).await,
            [team("Youth Red", "Youth", "/youth-red")]
        );
    });
}

/// Each stored team's `id` and name, group and path.
async fn with_ids(app: &TestApp) -> Vec<(i64, String, String, String)> {
    sqlx::query_as(
        "SELECT id, name, group_heading, source_ref FROM teams.team ORDER BY position, id",
    )
    .fetch_all(app.db())
    .await
    .unwrap()
}

#[test]
fn a_second_sync_with_nothing_changed_changes_nothing() {
    run(async {
        let (_site, app) = club(LIST).await;
        let first = sync(&app).await.unwrap();
        let before = with_ids(&app).await;
        let second = sync(&app).await.unwrap();
        assert_eq!(
            (first.as_str(), second.as_str(), with_ids(&app).await),
            ("4 added, 0 updated", "0 added, 0 updated", before)
        );
    });
}

#[test]
fn a_new_name_or_group_updates_the_team_which_keeps_its_id() {
    run(async {
        let (site, app) = club(&list_of(&[("/youth-red", "Youth Red"), ("/b", "B")])).await;
        sync(&app).await.unwrap();
        let before = with_ids(&app).await;
        let changed = list_of(&[("/youth-red", "Youth Green"), ("/b", "B")])
            .replace(">Youth</div>", ">Juniors</div>");
        site.serve("/our-teams", 200, &changed);
        let said = sync(&app).await.unwrap();
        let expected = vec![
            (
                before[0].0,
                "Youth Green".to_string(),
                "Juniors".to_string(),
                "/youth-red".to_string(),
            ),
            (
                before[1].0,
                "B".to_string(),
                "Juniors".to_string(),
                "/b".to_string(),
            ),
        ];
        assert_eq!(
            (said.as_str(), with_ids(&app).await),
            ("0 added, 2 updated", expected)
        );
    });
}

/// A dry run's report, without the lines on coaches without a user, as
/// [`sync`] has it.
async fn dry_run(app: &TestApp) -> String {
    let said = app.command(ADMIN, &["sync", "--dry-run"]).await.unwrap();
    let lines = said.lines();
    let kept = lines.filter(|line| !about_users(line));
    kept.collect::<Vec<_>>().join("\n")
}

#[test]
fn a_dry_run_says_what_would_change_and_stores_nothing() {
    run(async {
        let (site, app) = club(&list_of(&[("/youth-red", "Youth Red")])).await;
        let first = dry_run(&app).await;
        let nothing = stored(&app).await;
        sync(&app).await.unwrap();
        site.serve(
            "/our-teams",
            200,
            &list_of(&[("/youth-red", "Youth Green"), ("/b", "B")]),
        );
        let then = dry_run(&app).await;
        assert_eq!(
            (first.as_str(), nothing, then.as_str(), stored(&app).await),
            (
                "would add: Youth Red (Youth) /youth-red\n\
                 coach: Youth Red /youth-red: Anna Example (Coaches)\n\
                 1 would be added, 0 updated",
                vec![],
                "would update: Youth Green (Youth) /youth-red\nwould add: B (Youth) /b\n\
                 coach: Youth Green /youth-red: Anna Example (Coaches)\n\
                 coach: B /b: Anna Example (Coaches)\n\
                 1 would be added, 1 updated",
                vec![team("Youth Red", "Youth", "/youth-red")]
            )
        );
    });
}

#[test]
fn json_prints_the_result_as_json() {
    run(async {
        let (_site, app) = club(&list_of(&[("/youth-red", "Youth Red")])).await;
        let printed = app.command(ADMIN, &["sync", "--json"]).await.unwrap();
        let printed: Value = serde_json::from_str(&printed).unwrap();
        assert_eq!(
            printed,
            json!({
                "added": 1,
                "updated": 0,
                "teams": [
                    { "change": "added", "name": "Youth Red", "group": "Youth", "path": "/youth-red" }
                ],
                "delisted": [],
                "returned": [],
                "failed": [],
                "pages": [{
                    "name": "Youth Red",
                    "path": "/youth-red",
                    "coaches": [{ "name": "Anna Example", "role": "Coaches" }],
                    "practices": [],
                    "unread": []
                }],
                "linked": [],
                "not_linked": [
                    { "team": "Youth Red", "coach": "Anna Example", "why": "no_user" }
                ],
                "without_coaches": [],
                "lost_coaches": [],
                "lost_practices": [],
                "without_user": [{ "team": "Youth Red", "coach": "Anna Example" }]
            })
        );
    });
}

#[test]
fn a_list_that_answers_an_error_or_has_no_teams_fails_and_changes_nothing() {
    run(async {
        let (site, app) = club(LIST).await;
        sync(&app).await.unwrap();
        let before = with_ids(&app).await;
        let mut failures = Vec::new();
        for (status, body) in [(500, ""), (404, ""), (200, "<p>We have moved things.</p>")] {
            site.serve("/our-teams", status, body);
            failures.push(sync(&app).await.unwrap_err());
        }
        assert_eq!(
            (failures, with_ids(&app).await),
            (
                vec![
                    "the site answered 500".to_string(),
                    "the site has no page at the address".to_string(),
                    "there are no teams on the list".to_string(),
                ],
                before
            )
        );
    });
}

#[test]
fn the_list_may_be_at_any_path_and_nothing_else_is_asked_for() {
    run(async {
        let mut asked = Vec::new();
        for path in ["/our-teams", "/club/sections/all", "/page?id=7"] {
            let (site, app) = club("").await;
            site.serve(path, 200, LIST);
            set_address(&app, &format!("{}{path}", site.address)).await;
            sync(&app).await.unwrap();
            asked.push((stored(&app).await.len(), site.requested()));
        }
        let expected = |path: &str| {
            let asked = ["/robots.txt", path].into_iter().chain(PAGES);
            (4, asked.map(str::to_string).collect::<Vec<_>>())
        };
        assert_eq!(
            asked,
            [
                expected("/our-teams"),
                expected("/club/sections/all"),
                expected("/page?id=7")
            ]
        );
    });
}

/// Makes `/our-teams` lead to the list through this many redirects.
fn redirected(site: &Site, times: usize) {
    let mut from = "/our-teams".to_string();
    for step in 1..=times {
        let to = format!("/moved/{step}");
        site.serve(&from, 301, &to);
        from = to;
    }
    site.serve(&from, 200, LIST);
}

#[test]
fn five_redirects_are_followed_and_a_sixth_fails() {
    run(async {
        let mut answers = Vec::new();
        for times in [5, 6] {
            let (site, app) = club("").await;
            redirected(&site, times);
            answers.push((sync(&app).await, site.requested().len()));
        }
        assert_eq!(
            answers,
            [
                (Ok("4 added, 0 updated".to_string()), 11),
                (Err("too many redirects".to_string()), 7),
            ]
        );
    });
}

#[test]
fn a_redirect_to_another_website_is_refused() {
    run(async {
        let (site, app) = club("").await;
        let other = Site::start().await;
        let elsewhere = other.address.replace("127.0.0.1", "localhost");
        site.serve("/our-teams", 302, &format!("{elsewhere}/our-teams"));
        let failed = sync(&app).await.unwrap_err();
        assert_eq!(
            (failed.as_str(), other.requested()),
            ("the list is redirected to another website", vec![])
        );
    });
}

#[test]
fn the_robots_txt_of_where_the_list_leads_is_read_and_followed() {
    run(async {
        let (site, app) = club("").await;
        // The same host, served from another origin
        let other = Site::start().await;
        other.serve("/robots.txt", 200, "User-agent: *\nDisallow: /teams\n");
        site.serve("/our-teams", 301, &format!("{}/teams", other.address));
        let failed = sync(&app).await.unwrap_err();
        assert_eq!(
            (failed.as_str(), other.requested()),
            (
                "robots.txt does not allow the list",
                vec!["/robots.txt".to_string()]
            )
        );
    });
}

#[test]
fn a_robots_txt_redirected_to_one_on_the_same_website_is_read_there() {
    run(async {
        let (site, app) = club(LIST).await;
        let other = Site::start().await;
        other.serve("/robots.txt", 200, "");
        other.serve("/our-teams", 200, LIST);
        site.serve("/robots.txt", 301, &format!("{}/robots.txt", other.address));
        site.serve("/our-teams", 301, &format!("{}/our-teams", other.address));
        sync(&app).await.unwrap();
        // Its rules are read once, though the list leads there too
        let asked: Vec<&str> = ["/robots.txt", "/our-teams"]
            .into_iter()
            .chain(PAGES)
            .collect();
        assert_eq!(other.requested(), asked);
    });
}

#[test]
fn nothing_but_robots_txt_is_asked_for_when_it_cannot_be_read() {
    run(async {
        let mut answers = Vec::new();
        for (status, body) in [(500, ""), (404, ""), (301, "/elsewhere.txt")] {
            let (site, app) = club(LIST).await;
            site.serve("/robots.txt", status, body);
            let failed = sync(&app).await.unwrap_err();
            let told = failed.starts_with("could not read robots.txt, nothing is fetched: ");
            answers.push((told, site.requested()));
        }
        assert_eq!(answers, vec![(true, vec!["/robots.txt".to_string()]); 3]);
    });
}

#[test]
fn a_disallowed_list_is_not_fetched() {
    run(async {
        let (site, app) = club(LIST).await;
        site.serve("/robots.txt", 200, "User-agent: *\nDisallow: /our-\n");
        let failed = sync(&app).await.unwrap_err();
        assert_eq!(
            (failed.as_str(), site.requested()),
            (
                "robots.txt does not allow the list",
                vec!["/robots.txt".to_string()]
            )
        );
    });
}

#[test]
fn the_pause_of_the_source_is_kept_between_requests() {
    run(async {
        let (site, app) = club(LIST).await;
        let admin = app.admin().await;
        let source = json!({
            "address": format!("{}/our-teams", site.address),
            "coach_headings": ["Coaches"],
            "other_headings": [],
            "pause_ms": 300
        });
        app.send(&admin, "PUT", "/admin/source", source).await;
        let start = std::time::Instant::now();
        sync(&app).await.unwrap();
        assert!(start.elapsed().as_millis() >= 300);
    });
}

/// Starts a sync of a list that never comes, does `meanwhile` once the site
/// has been asked for it, and then cuts the sync off.
async fn while_syncing<T>(site: &Site, app: &TestApp, meanwhile: impl Future<Output = T>) -> T {
    stuck_at("/our-teams", site, app, meanwhile).await
}

/// Like [`while_syncing`], for a sync that gets as far as `page`.
async fn stuck_at<T>(
    page: &str,
    site: &Site,
    app: &TestApp,
    meanwhile: impl Future<Output = T>,
) -> T {
    site.serve(page, SILENT, "");
    let asked = async {
        while !site.requested().iter().any(|path| path == page) {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        meanwhile.await
    };
    tokio::select! {
        ended = sync(app) => panic!("the sync ended: {ended:?}"),
        got = asked => got,
    }
}

#[test]
fn a_second_sync_while_one_is_going_is_refused() {
    run(async {
        let (site, app) = club(LIST).await;
        let refused = while_syncing(&site, &app, async {
            [
                sync(&app).await,
                app.command(ADMIN, &["sync", "--dry-run"]).await,
            ]
        })
        .await;
        let expected = Err("a sync is already running".to_string());
        assert_eq!(refused, [expected.clone(), expected]);
    });
}

#[test]
fn a_run_that_was_cut_off_is_read_as_interrupted() {
    run(async {
        let (site, app) = club(LIST).await;
        while_syncing(&site, &app, async {}).await;
        // The database takes a moment to notice that the lock is given up
        let mut status = String::new();
        for _ in 0..500 {
            status = history(app.db()).await.unwrap()[0].status.clone();
            if status != "running" {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        assert_eq!(status, "interrupted");
    });
}

#[test]
fn a_run_has_who_started_it_when_it_ran_and_how_it_ended() {
    run(async {
        let (site, app) = club(LIST).await;
        sync(&app).await.unwrap();
        site.serve("/our-teams", 500, "");
        sync(&app).await.unwrap_err();
        app.command(ADMIN, &["sync", "--dry-run"])
            .await
            .unwrap_err();
        let admin: i64 = sqlx::query_scalar("SELECT id FROM skali.users WHERE email = $1")
            .bind(ADMIN)
            .fetch_one(app.db())
            .await
            .unwrap();
        let runs: Vec<_> = history(app.db())
            .await
            .unwrap()
            .into_iter()
            .map(|run| {
                let ended = run.ended.is_some_and(|ended| ended >= run.started);
                let counts = (run.added, run.updated);
                (run.started_by, ended, run.status, counts, run.errors)
            })
            .collect();
        let failed = vec!["the site answered 500".to_string()];
        assert_eq!(
            runs,
            [
                (Some(admin), true, "failed".to_string(), (0, 0), failed),
                (Some(admin), true, "done".to_string(), (4, 0), vec![]),
            ]
        );
    });
}

/// How many advisory locks are held in the app's database.
async fn held_locks(app: &TestApp) -> i64 {
    sqlx::query_scalar(
        "SELECT count(*) FROM pg_locks WHERE locktype = 'advisory'
             AND database = (SELECT oid FROM pg_database WHERE datname = current_database())",
    )
    .fetch_one(app.db())
    .await
    .unwrap()
}

#[test]
fn runs_follow_at_once_and_the_last_20_are_kept() {
    run(async {
        let (site, app) = club(LIST).await;
        site.serve("/our-teams", 500, "");
        for _ in 0..21 {
            sync(&app).await.unwrap_err();
            // The next one can start at once
            assert_eq!(held_locks(&app).await, 0);
        }
        assert_eq!(history(app.db()).await.unwrap().len(), 20);
    });
}

#[test]
fn a_sync_is_audited_as_it_starts_also_one_that_fails_but_no_dry_run() {
    run(async {
        let (site, app) = club(LIST).await;
        app.command(ADMIN, &["sync", "--dry-run"]).await.unwrap();
        sync(&app).await.unwrap();
        site.serve("/our-teams", 500, "");
        sync(&app).await.unwrap_err();
        let audited: Vec<(String, Value)> = sqlx::query_as(
            "SELECT u.email || ' ' || a.action, a.details FROM skali.audit_log a
             JOIN skali.users u ON u.id = a.actor_user_id
             WHERE a.action LIKE 'teams.sync.%' ORDER BY a.id",
        )
        .fetch_all(app.db())
        .await
        .unwrap();
        // The latest run first
        let runs = history(app.db()).await.unwrap();
        let started = "admin@club.example teams.sync.started".to_string();
        assert_eq!(
            audited,
            [&runs[1], &runs[0]].map(|run| (started.clone(), json!({ "run": run.id })))
        );
    });
}

#[test]
fn a_user_without_the_permission_is_refused_the_command() {
    run(async {
        let (site, app) = club(LIST).await;
        app.user("bob@club.example").await;
        let answer = app.command("bob@club.example", &["sync"]).await;
        assert_eq!((answer.is_err(), site.requested()), (true, vec![]));
    });
}

/// A team page with these lines in its introduction.
fn team_page(lines: &[&str]) -> String {
    let lines: String = lines.iter().map(|line| format!("<p>{line}</p>")).collect();
    format!(
        "<div class=\"colMid\"><div class=\"section-content published\">\
         <div class=\"template template-type-1\"><div class=\"template-text\">{lines}\
         </div></div></div></div>"
    )
}

/// The team, name and role of each stored coach.
async fn coaches(app: &TestApp) -> Vec<(String, String, String)> {
    sqlx::query_as(
        "SELECT t.name, c.name, c.role FROM teams.coach c JOIN teams.team t ON t.id = c.team_id
         ORDER BY t.position, c.position",
    )
    .fetch_all(app.db())
    .await
    .unwrap()
}

fn coach(team: &str, name: &str, role: &str) -> (String, String, String) {
    (team.to_string(), name.to_string(), role.to_string())
}

#[test]
fn a_sync_adds_changes_and_removes_coaches_as_the_page_does() {
    run(async {
        let (site, app) = club(&list_of(&[("/youth-red", "Youth Red")])).await;
        let first = ["Coaches", "Anna Example", "Bertil Example"];
        site.serve("/youth-red", 200, &team_page(&first));
        sync(&app).await.unwrap();
        let added = coaches(&app).await;
        let then = ["Leaders", "Anna Example", "Cecilia Example"];
        site.serve("/youth-red", 200, &team_page(&then));
        sync(&app).await.unwrap();
        assert_eq!(
            (added, coaches(&app).await),
            (
                vec![
                    coach("Youth Red", "Anna Example", "Coaches"),
                    coach("Youth Red", "Bertil Example", "Coaches"),
                ],
                vec![
                    coach("Youth Red", "Anna Example", "Leaders"),
                    coach("Youth Red", "Cecilia Example", "Leaders"),
                ]
            )
        );
    });
}

/// Serves a page with one coach for each of these teams.
fn serve_coaches(site: &Site, paths: &[&str]) {
    for path in paths {
        site.serve(path, 200, &team_page(&["Coaches", "Anna Example"]));
    }
}

#[test]
fn a_page_that_fails_leaves_the_team_s_coaches_and_is_named() {
    run(async {
        let (site, app) = club(&list_of(&[("/a", "A"), ("/b", "B"), ("/c", "C")])).await;
        serve_coaches(&site, &["/a", "/b", "/c"]);
        sync(&app).await.unwrap();
        let before = coaches(&app).await;
        site.serve("/a", 500, "");
        site.serve("/b", 302, "/b-new");
        site.serve("/robots.txt", 200, "User-agent: *\nDisallow: /c\n");
        let said = sync(&app).await.unwrap();
        let latest = history(app.db()).await.unwrap().remove(0);
        let failed = [
            "A (/a): the site answered 500",
            "B (/b): the page is redirected",
            "C (/c): robots.txt does not allow the page",
        ];
        assert_eq!(
            (
                said.as_str(),
                coaches(&app).await,
                latest.status.as_str(),
                latest.errors,
                site.requested().contains(&"/b-new".to_string()),
            ),
            (
                "0 added, 0 updated\n\
                 failed: A /a: the site answered 500\n\
                 failed: B /b: the page is redirected\n\
                 failed: C /c: robots.txt does not allow the page",
                before,
                "done_with_errors",
                failed.map(str::to_string).to_vec(),
                false,
            )
        );
    });
}

#[test]
fn the_result_names_teams_without_coaches_unread_lines_and_lost_coaches() {
    run(async {
        let (site, app) = club(&list_of(&[("/a", "A"), ("/b", "B")])).await;
        let page = ["Coaches", "Anna Example", "we meet outside"];
        site.serve("/a", 200, &team_page(&page));
        site.serve("/b", 200, &team_page(&["Welcome"]));
        let first = sync(&app).await.unwrap();
        site.serve("/a", 200, &team_page(&["Welcome"]));
        let second = sync(&app).await.unwrap();
        assert_eq!(
            (first.as_str(), second.as_str(), coaches(&app).await),
            (
                "2 added, 0 updated\n\
                 without coaches: B /b\n\
                 unread: A /a: we meet outside",
                "0 added, 1 updated\n\
                 had coaches, now none: A /a\n\
                 without coaches: A /a\n\
                 without coaches: B /b",
                vec![]
            )
        );
    });
}

/// How many teams, coaches, unread lines and runs are stored.
async fn counts(app: &TestApp) -> (i64, i64, i64, i64) {
    sqlx::query_as(
        "SELECT (SELECT count(*) FROM teams.team), (SELECT count(*) FROM teams.coach),
             (SELECT count(*) FROM teams.unread_line), (SELECT count(*) FROM teams.run)",
    )
    .fetch_one(app.db())
    .await
    .unwrap()
}

#[test]
fn unread_lines_are_kept_with_the_run_and_a_dry_run_only_prints_them() {
    run(async {
        let (site, app) = club(&list_of(&[("/a", "A")])).await;
        let page = ["Coaches", "Anna Example", "we meet outside"];
        site.serve("/a", 200, &team_page(&page));
        let printed = dry_run(&app).await;
        let after_dry_run = counts(&app).await;
        sync(&app).await.unwrap();
        let kept: Vec<(i64, String, String)> = sqlx::query_as(
            "SELECT u.run_id, t.name, u.line FROM teams.unread_line u
             JOIN teams.team t ON t.id = u.team_id",
        )
        .fetch_all(app.db())
        .await
        .unwrap();
        let run_id = history(app.db()).await.unwrap()[0].id;
        assert_eq!(
            (printed.as_str(), after_dry_run, kept),
            (
                "would add: A (Youth) /a\n\
                 coach: A /a: Anna Example (Coaches)\n\
                 unread: A /a: we meet outside\n\
                 1 would be added, 0 updated",
                (0, 0, 0, 0),
                vec![(run_id, "A".to_string(), "we meet outside".to_string())]
            )
        );
    });
}

/// Every row of the module's tables of teams, and of the audit log, as text.
async fn everything_stored(app: &TestApp) -> String {
    let mut all = String::new();
    for table in [
        "teams.team",
        "teams.coach",
        "teams.unread_line",
        "teams.run",
        "skali.audit_log",
    ] {
        let rows: Vec<String> = sqlx::query_scalar(&format!("SELECT r::text FROM {table} r"))
            .fetch_all(app.db())
            .await
            .unwrap();
        all.push_str(&rows.join("\n"));
    }
    all
}

#[test]
fn no_phone_number_email_address_or_player_gets_anywhere() {
    run(async {
        let logs = record_logs();
        let (site, app) = club(&list_of(&[("/youth-red", "Youth Red")])).await;
        site.serve("/youth-red", 200, TEAM_PAGE);
        let mut all = String::new();
        for arguments in [
            &["sync", "--dry-run"][..],
            &["sync", "--dry-run", "--json"],
            &["sync"],
            &["sync", "--json"],
        ] {
            all.push_str(&app.command(ADMIN, arguments).await.unwrap());
        }
        all.push_str(&everything_stored(&app).await);
        all.push_str(&logs.text());
        let secrets = [
            "070-",
            "0701234567",
            "123 45 67",
            "765 43 21",
            "222 33 44",
            // Not `@club` alone: the admin who syncs has such an address
            "anna@",
            "cecilia@",
            "(at)",
            "Player",
        ];
        let found: Vec<&str> = secrets
            .into_iter()
            .filter(|secret| all.contains(secret))
            .collect();
        // What is around them did get there
        let read = [
            "Anna Example",
            "Bertil Example",
            "Call or write to any time",
            "Sample Hall",
            "bring shoes",
            "Onsdag ring eller",
        ];
        assert_eq!(
            (found, read.map(|text| all.contains(text))),
            (vec![], [true; 6])
        );
    });
}

#[test]
fn only_robots_txt_the_list_and_the_team_pages_are_asked_for_with_the_pause_between() {
    run(async {
        let (site, app) = club(&list_of(&[("/youth-red", "Youth Red"), ("/b", "B")])).await;
        site.serve("/youth-red", 200, TEAM_PAGE);
        let admin = app.admin().await;
        let source = json!({
            "address": format!("{}/our-teams", site.address),
            "coach_headings": ["Coaches"],
            "other_headings": [],
            "pause_ms": 200
        });
        app.send(&admin, "PUT", "/admin/source", source).await;
        let start = std::time::Instant::now();
        sync(&app).await.unwrap();
        let paused = start.elapsed().as_millis() >= 3 * 200;
        assert_eq!(
            (site.requested(), paused),
            (
                ["/robots.txt", "/our-teams", "/youth-red", "/b"]
                    .map(str::to_string)
                    .to_vec(),
                true
            )
        );
    });
}

#[test]
fn a_run_that_is_going_says_how_far_it_has_come() {
    run(async {
        let (site, app) = club(&list_of(&[("/a", "A"), ("/b", "B"), ("/c", "C")])).await;
        serve_coaches(&site, &["/a"]);
        let so_far = stuck_at("/b", &site, &app, async {
            sqlx::query_as::<_, (i64, i64, Option<String>)>(
                "SELECT fetched, queue_left, current_page FROM teams.run",
            )
            .fetch_one(app.db())
            .await
            .unwrap()
        })
        .await;
        assert_eq!(so_far, (1, 1, Some("/b".to_string())));
    });
}

#[test]
fn a_weekday_line_that_cannot_be_read_is_unread_except_in_the_news() {
    run(async {
        let (site, app) = club(&list_of(&[("/a", "A")])).await;
        let news = "<div class=\"colMid\"><div class=\"start-news\">\
             <div class=\"section-content published\"><div class=\"template-text\">\
             <p>Måndag 17.00-18.00 Example Hall</p><p>Tisdag we meet outside</p>\
             </div></div></div></div>";
        let page = team_page(&["Welcome", "Onsdag 17-18.30", "Coaches", "Anna Example"]);
        site.serve("/a", 200, &format!("{page}{news}"));
        let said = sync(&app).await.unwrap();
        let kept: Vec<String> = sqlx::query_scalar("SELECT line FROM teams.unread_line")
            .fetch_all(app.db())
            .await
            .unwrap();
        assert_eq!(
            (said.as_str(), kept),
            (
                "1 added, 0 updated\nunread: A /a: Onsdag 17-18.30",
                vec!["Onsdag 17-18.30".to_string()]
            )
        );
    });
}

/// The team, weekday, times, hall and note of each stored practice.
async fn practices(app: &TestApp) -> Vec<String> {
    sqlx::query_scalar(
        "SELECT concat_ws('|', t.name, p.weekday, to_char(p.starts_at, 'HH24:MI'),
             to_char(p.ends_at, 'HH24:MI'), p.venue, p.note)
         FROM teams.practice p JOIN teams.team t ON t.id = p.team_id
         ORDER BY t.position, p.position",
    )
    .fetch_all(app.db())
    .await
    .unwrap()
}

#[test]
fn a_sync_adds_changes_and_removes_practices_as_the_page_does() {
    run(async {
        let (site, app) = club(&list_of(&[("/a", "A")])).await;
        let first = [
            "Måndag 17.00-18.30 Example Hall",
            "Torsdagar: Sample Hall 18:00-19:00 (outdoors in May)",
        ];
        site.serve("/a", 200, &team_page(&first));
        sync(&app).await.unwrap();
        let added = practices(&app).await;
        site.serve("/a", 200, &team_page(&["Tisdag 16.00-17.00 Example Hall"]));
        sync(&app).await.unwrap();
        let changed = practices(&app).await;
        site.serve("/a", 500, "");
        sync(&app).await.unwrap();
        let after_failure = practices(&app).await;
        site.serve("/a", 200, &team_page(&["Welcome"]));
        sync(&app).await.unwrap();
        let tuesday = vec!["A|2|16:00|17:00|Example Hall|".to_string()];
        assert_eq!(
            (added, changed, after_failure, practices(&app).await),
            (
                vec![
                    "A|1|17:00|18:30|Example Hall|".to_string(),
                    "A|4|18:00|19:00|Sample Hall|outdoors in May".to_string(),
                ],
                tuesday.clone(),
                tuesday,
                vec![]
            )
        );
    });
}

#[test]
fn the_result_names_teams_that_had_practices_and_now_have_none() {
    run(async {
        let (site, app) = club(&list_of(&[("/a", "A"), ("/b", "B")])).await;
        let coach = ["Coaches", "Anna Example", ""];
        let practising = team_page(&[&coach[..], &["Måndag 17.00-18.30"]].concat());
        site.serve("/a", 200, &practising);
        site.serve("/b", 200, &team_page(&coach));
        sync(&app).await.unwrap();
        site.serve("/a", 200, &team_page(&coach));
        assert_eq!(
            sync(&app).await.unwrap(),
            "0 added, 0 updated\nhad practices, now none: A /a"
        );
    });
}

#[test]
fn a_dry_run_prints_the_practices_and_stores_nothing() {
    run(async {
        let (site, app) = club(&list_of(&[("/a", "A")])).await;
        let page = [
            "Måndag 17.00-18.30",
            "Torsdagar Example Hall 18:00-19:00 (outdoors in May)",
        ];
        site.serve("/a", 200, &team_page(&page));
        let printed = dry_run(&app).await;
        let json = app.command(ADMIN, &["sync", "--dry-run", "--json"]).await;
        let json: Value = serde_json::from_str(&json.unwrap()).unwrap();
        assert_eq!(
            (
                printed.as_str(),
                json["pages"][0]["practices"][1].clone(),
                practices(&app).await,
            ),
            (
                "would add: A (Youth) /a\n\
                 practice: A /a: Monday 17:00-18:30\n\
                 practice: A /a: Thursday 18:00-19:00, Example Hall (outdoors in May)\n\
                 without coaches: A /a\n\
                 1 would be added, 0 updated",
                json!({
                    "weekday": "thursday",
                    "starts_at": "18:00",
                    "ends_at": "19:00",
                    "venue": "Example Hall",
                    "note": "outdoors in May"
                }),
                vec![],
            )
        );
    });
}

/// The lines of a sync's report about coaches without a user.
fn without_user(said: &str) -> Vec<&str> {
    let start = "coach without user: ";
    said.lines()
        .filter(|line| line.starts_with(start))
        .collect()
}

#[test]
fn a_sync_names_each_coach_without_a_user() {
    run(async {
        let (site, app) = club(&list_of(&[("/youth-red", "Youth Red")])).await;
        let page = team_page(&["Coaches", "Anna Example", "Bertil Example"]);
        site.serve("/youth-red", 200, &page);
        let cecilia = app.register_user("Cecilia Example").await;
        sync(&app).await.unwrap();
        // One coach added by hand has a user, and is not named
        sqlx::query(
            "INSERT INTO teams.coach (team_id, name, role, origin, position, user_id)
             SELECT id, 'Cecilia Example', '', 'manual', 0, $1 FROM teams.team",
        )
        .bind(cecilia)
        .execute(app.db())
        .await
        .unwrap();
        let said = app.command(ADMIN, &["sync"]).await.unwrap();
        assert_eq!(
            without_user(&said),
            [
                "coach without user: Youth Red Anna Example",
                "coach without user: Youth Red Bertil Example"
            ]
        );
    });
}

#[test]
fn a_link_stays_while_the_coach_s_name_stays_and_a_manual_coach_keeps_it() {
    run(async {
        let (site, app) = club(&list_of(&[("/youth-red", "Youth Red")])).await;
        let first = ["Coaches", "Anna Example", "Bertil Example"];
        site.serve("/youth-red", 200, &team_page(&first));
        sync(&app).await.unwrap();
        let anna = app.register_user("Anna Example").await;
        sqlx::query(
            "INSERT INTO teams.coach (team_id, name, role, origin, position)
             SELECT id, 'Cecilia Example', '', 'manual', 0 FROM teams.team",
        )
        .execute(app.db())
        .await
        .unwrap();
        sqlx::query("UPDATE teams.coach SET user_id = $1")
            .bind(anna)
            .execute(app.db())
            .await
            .unwrap();
        // Anna stays under another heading, and Bertil leaves the page
        let then = ["Leaders", "Anna Example", "David Example"];
        site.serve("/youth-red", 200, &team_page(&then));
        sync(&app).await.unwrap();
        // And is back after that
        site.serve("/youth-red", 200, &team_page(&first));
        sync(&app).await.unwrap();
        let linked: Vec<(String, Option<i64>)> =
            sqlx::query_as("SELECT name, user_id FROM teams.coach ORDER BY name")
                .fetch_all(app.db())
                .await
                .unwrap();
        assert_eq!(
            linked,
            [
                ("Anna Example".to_string(), Some(anna)),
                ("Bertil Example".to_string(), None),
                ("Cecilia Example".to_string(), Some(anna)),
            ]
        );
    });
}

#[test]
fn a_dry_run_names_the_coaches_without_a_user_as_the_sync_then_does() {
    run(async {
        let (site, app) = club(&list_of(&[("/youth-red", "Youth Red")])).await;
        site.serve("/youth-red", 200, &team_page(&["Coaches", "Anna Example"]));
        sync(&app).await.unwrap();
        // Anna is linked, and a coach added by hand has a user
        let anna = app.register_user("Anna Example").await;
        let cecilia = app.register_user("Cecilia Example").await;
        sqlx::query("UPDATE teams.coach SET user_id = $1")
            .bind(anna)
            .execute(app.db())
            .await
            .unwrap();
        sqlx::query(
            "INSERT INTO teams.coach (team_id, name, role, origin, position, user_id)
             SELECT id, 'Cecilia Example', '', 'manual', 0, $1 FROM teams.team",
        )
        .bind(cecilia)
        .execute(app.db())
        .await
        .unwrap();
        // A team added by hand, with a coach without a user
        sqlx::query(
            "WITH walkers AS (
                 INSERT INTO teams.team (name, origin, group_heading)
                 VALUES ('Walkers', 'manual', '') RETURNING id)
             INSERT INTO teams.coach (team_id, name, role, origin, position)
             SELECT id, 'David Example', '', 'manual', 0 FROM walkers",
        )
        .execute(app.db())
        .await
        .unwrap();
        // Bertil is new on the page, and so is the team B, whose Anna is linked
        let page = team_page(&["Coaches", "Anna Example", "Bertil Example"]);
        site.serve("/youth-red", 200, &page);
        let list = list_of(&[("/youth-red", "Youth Red"), ("/b", "B")]);
        site.serve("/our-teams", 200, &list);
        let planned = app.command(ADMIN, &["sync", "--dry-run"]).await.unwrap();
        let json = app.command(ADMIN, &["sync", "--dry-run", "--json"]).await;
        let json: Value = serde_json::from_str(&json.unwrap()).unwrap();
        let said = app.command(ADMIN, &["sync"]).await.unwrap();
        let named = [
            "coach without user: Youth Red Bertil Example",
            "coach without user: Walkers David Example",
        ];
        assert_eq!(
            (
                without_user(&planned),
                json["without_user"].clone(),
                without_user(&said)
            ),
            (
                named.to_vec(),
                json!([
                    { "team": "Youth Red", "coach": "Bertil Example" },
                    { "team": "Walkers", "coach": "David Example" }
                ]),
                named.to_vec()
            )
        );
    });
}

/// The names of the first team's coaches, as an admin is given them.
async fn coach_order(app: &TestApp) -> Vec<String> {
    let admin = app.admin().await;
    let teams = app.send(&admin, "GET", "/admin/teams", json!(null)).await;
    let coaches = teams.body["teams"][0]["coaches"]
        .as_array()
        .unwrap()
        .clone();
    let names = coaches.iter().map(|coach| coach["name"].as_str().unwrap());
    names.map(str::to_string).collect()
}

#[test]
fn a_sync_keeps_the_order_of_the_coaches_added_by_hand() {
    run(async {
        let (site, app) = club(&list_of(&[("/youth-red", "Youth Red")])).await;
        let first = ["Coaches", "Bo Example", "Maria Example"];
        site.serve("/youth-red", 200, &team_page(&first));
        sync(&app).await.unwrap();
        let admin = app.admin().await;
        let id = with_ids(&app).await[0].0;
        for name in ["Cecilia Example", "Anna Example"] {
            let coach = json!({ "name": name, "role": "" });
            let path = format!("/admin/teams/{id}/coaches");
            app.send(&admin, "POST", &path, coach).await;
        }
        let before = coach_order(&app).await;
        let then = ["Coaches", "BO EXAMPLE", "David Example"];
        site.serve("/youth-red", 200, &team_page(&then));
        sync(&app).await.unwrap();
        assert_eq!(
            (before[2..].to_vec(), coach_order(&app).await),
            (
                vec!["Cecilia Example".to_string(), "Anna Example".to_string()],
                [
                    "BO EXAMPLE",
                    "David Example",
                    "Cecilia Example",
                    "Anna Example"
                ]
                .map(str::to_string)
                .to_vec()
            )
        );
    });
}

#[test]
fn a_changed_coach_name_counts_the_team_as_updated_in_a_run_and_a_dry_run() {
    run(async {
        let (site, app) = club(&list_of(&[("/youth-red", "Youth Red"), ("/b", "B")])).await;
        sync(&app).await.unwrap();
        // Only the order and a role differ: no name has changed
        let page = |names: [&str; 2]| team_page(&["Coaches", names[0], names[1]]);
        site.serve("/b", 200, &page(["Anna Example", "Bertil Example"]));
        sync(&app).await.unwrap();
        site.serve("/b", 200, &page(["Bertil Example", "Anna Example"]));
        let same = sync(&app).await.unwrap();
        site.serve("/youth-red", 200, &team_page(&["Coaches", "Anna Sample"]));
        let planned = dry_run(&app).await;
        let json = app.command(ADMIN, &["sync", "--dry-run", "--json"]).await;
        let json: Value = serde_json::from_str(&json.unwrap()).unwrap();
        let said = sync(&app).await.unwrap();
        assert_eq!(
            (
                same.as_str(),
                planned.lines().last(),
                json["updated"].clone(),
                json["teams"][0]["path"].clone(),
                said.as_str()
            ),
            (
                "0 added, 0 updated",
                Some("0 would be added, 1 updated"),
                json!(1),
                json!("/youth-red"),
                "0 added, 1 updated"
            )
        );
    });
}
