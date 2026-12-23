//! The tick on a test database, fed with made-up text, with "now" given.

use chrono::{DateTime, Utc};
use skali_module_api::sqlx;
use skali_testing::{run, TestApp};

use super::*;
use crate::sync::{By, Trigger};
use crate::sync_routes_tests::Logged;
use crate::{api, repo};

const ADMIN: &str = "admin@club.example";
const URL: &str = "https://calendar.example/feed.ics";

async fn app() -> TestApp {
    let app = TestApp::new(crate::module()).await;
    app.admin().await;
    app
}

async fn command(app: &TestApp, args: &[&str]) {
    app.command(ADMIN, args).await.unwrap();
}

/// A season of `year` with a source in `timezone`, planned on `dates`.
async fn season(app: &TestApp, (half, year): (&str, i32), timezone: &str, dates: &[&str]) {
    let year_text = year.to_string();
    command(
        app,
        &["seasons", "add", "--half", half, "--year", &year_text],
    )
    .await;
    let name = format!(
        "{}-{}",
        if half == "spring" { "VT" } else { "HT" },
        &year_text[2..]
    );
    let source = ["seasons", "set-source", &name, "--url", URL];
    let more = ["--team-suffix", "Example Club", "--timezone", timezone];
    command(app, &[&source[..], &more].concat()).await;
    plan(app, &name, dates).await;
}

async fn plan(app: &TestApp, name: &str, dates: &[&str]) {
    command(app, &[&["seasons", "set-dates", name], dates].concat()).await;
}

/// An instant such as `2098-07-01T12:00:00Z`.
fn at(instant: &str) -> DateTime<Utc> {
    instant.parse().unwrap()
}

/// A calendar with a match in August 2098 for each uid.
fn calendar(uids: &[&str]) -> Vec<u8> {
    let events: String = uids
        .iter()
        .map(|uid| {
            format!(
                "BEGIN:VEVENT\nUID:{uid}\nSUMMARY:Match // F11 Example Club\n\
                 DTSTART:20980810T100000\nEND:VEVENT\n"
            )
        })
        .collect();
    format!("BEGIN:VCALENDAR\n{events}END:VCALENDAR\n").into_bytes()
}

/// Runs the tick at `now`, every season's calendar being `feed`.
async fn tick(app: &TestApp, now: &str, feed: Result<Vec<u8>, &str>) -> Result<(), String> {
    let feed = feed.map_err(str::to_string);
    run_due(&app.system_context(), at(now), |_| {
        let feed = feed.clone();
        async move { feed }
    })
    .await
}

async fn named(app: &TestApp, name: &str) -> Season {
    api::seasons(&app.system_context())
        .await
        .unwrap()
        .into_iter()
        .find(|season| season.name == name)
        .expect("the season")
}

/// The sync dates of a season, and how each of its runs ended, the latest
/// first: trigger, user and result.
async fn state(app: &TestApp, name: &str) -> (Vec<String>, Vec<String>) {
    let ctx = app.system_context();
    let season = named(app, name).await;
    let runs = api::runs(&ctx, season.id, None).await.unwrap();
    (
        season.sync_dates.iter().map(ToString::to_string).collect(),
        runs.iter()
            .map(|run| {
                let user = run.actor_user_id.map_or("no user", |_| "a user");
                format!("{} {user} {}", run.trigger, run.result.as_str())
            })
            .collect(),
    )
}

#[test]
fn only_a_season_with_a_date_due_in_its_sources_timezone_is_synced() {
    run(async {
        let app = app().await;
        // 20:00 UTC on 30 June is 1 July in Auckland and not yet in Stockholm
        let dates = ["2098-07-01", "2098-10-01"];
        season(&app, ("autumn", 2098), "Pacific/Auckland", &dates).await;
        season(&app, ("spring", 2099), "Europe/Stockholm", &["2098-07-01"]).await;
        tick(&app, "2098-06-30T20:00:00Z", Ok(calendar(&["a"])))
            .await
            .unwrap();
        let (due_dates, due_runs) = state(&app, "HT-98").await;
        let (later_dates, later_runs) = state(&app, "VT-99").await;
        assert_eq!(
            (due_runs.len(), &due_dates[1], later_runs.len(), later_dates),
            (
                1,
                &"2098-10-01".to_string(),
                0,
                vec!["2098-07-01".to_string()]
            )
        );
    });
}

/// The run that each sync date of a season is linked to, and the season's
/// runs, the latest first.
async fn links(app: &TestApp, name: &str) -> (Vec<Option<i64>>, Vec<i64>) {
    let ctx = app.system_context();
    let season = named(app, name).await;
    let runs = api::runs(&ctx, season.id, None).await.unwrap();
    (
        season.sync_dates.iter().map(|date| date.run_id).collect(),
        runs.iter().map(|run| run.id).collect(),
    )
}

#[test]
fn several_due_dates_get_one_run_by_the_schedule_and_all_get_its_result_and_link() {
    run(async {
        let app = app().await;
        let dates = ["2098-07-01", "2098-08-01", "2098-10-01"];
        season(&app, ("autumn", 2098), "Europe/Stockholm", &dates).await;
        tick(&app, "2098-08-15T12:00:00Z", Ok(calendar(&["a"])))
            .await
            .unwrap();
        let (linked, runs) = links(&app, "HT-98").await;
        let run = runs.first().copied();
        assert_eq!(
            (state(&app, "HT-98").await, linked),
            (
                (
                    vec![
                        "2098-07-01 (done)".to_string(),
                        "2098-08-01 (done)".to_string(),
                        "2098-10-01".to_string()
                    ],
                    vec!["schedule no user ok".to_string()]
                ),
                vec![run, run, None]
            )
        );
    });
}

/// Sync now with the confirmation that lets it delete more than half.
async fn confirmed_by_hand(app: &TestApp, name: &str, now: &str, feed: Vec<u8>) {
    let by = By {
        trigger: Trigger::Manual,
        actor: None,
        confirmed: true,
    };
    let season = named(app, name).await;
    let ctx = app.system_context();
    sync::sync(ctx.db(), &season, async { Ok(feed) }, by, at(now))
        .await
        .unwrap();
}

#[test]
fn a_failed_or_stopped_date_is_tried_again_until_a_sync_goes_through() {
    run(async {
        let app = app().await;
        season(&app, ("autumn", 2098), "Europe/Stockholm", &["2098-07-01"]).await;
        tick(&app, "2098-07-01T12:00:00Z", Ok(calendar(&["a", "b", "c"])))
            .await
            .unwrap();
        plan(&app, "HT-98", &["2098-08-01", "2098-10-01"]).await;
        let mut seen = Vec::new();
        for (now, feed) in [
            ("2098-08-01T12:00:00Z", Err("the server is away")),
            // Two of three games gone: the guard stops it, twice
            ("2098-08-02T12:00:00Z", Ok(calendar(&["a"]))),
            ("2098-08-03T12:00:00Z", Ok(calendar(&["a"]))),
        ] {
            tick(&app, now, feed).await.unwrap();
            seen.push(state(&app, "HT-98").await.0[1].clone());
        }
        confirmed_by_hand(&app, "HT-98", "2098-08-03T13:00:00Z", calendar(&["a"])).await;
        tick(&app, "2098-08-04T12:00:00Z", Ok(calendar(&["a"])))
            .await
            .unwrap();
        let (dates, runs) = state(&app, "HT-98").await;
        assert_eq!(
            (seen, dates, runs),
            (
                vec!["2098-08-01 (failed)".to_string(); 3],
                vec![
                    "2098-07-01 (done)".to_string(),
                    "2098-08-01 (done)".to_string(),
                    "2098-10-01".to_string()
                ],
                [
                    "schedule no user ok",
                    "manual no user ok",
                    "schedule no user stopped",
                    "schedule no user stopped",
                    "schedule no user failed",
                    "schedule no user ok",
                ]
                .map(str::to_string)
                .to_vec()
            )
        );
    });
}

#[test]
fn the_declared_tick_fetches_and_records_a_calendar_that_does_not_answer() {
    run(async {
        let app = app().await;
        season(&app, ("autumn", 2098), "Europe/Stockholm", &["2000-01-01"]).await;
        let source = ["seasons", "set-source", "HT-98", "--url"];
        command(&app, &[&source[..], &["https://127.0.0.1:1/"]].concat()).await;
        let ticked = app.tick().await;
        assert_eq!(
            (ticked, state(&app, "HT-98").await),
            (
                Ok(()),
                (
                    vec!["2000-01-01 (failed)".to_string()],
                    vec!["schedule no user failed".to_string()]
                )
            )
        );
    });
}

#[test]
fn a_season_that_cannot_be_synced_is_logged_and_left_and_the_others_are_synced() {
    let logged = Logged::default();
    let writer = logged.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_writer(move || writer.clone())
        .with_ansi(false)
        .finish();
    let _default = tracing::subscriber::set_default(subscriber);
    // On one thread, so that the lines are caught
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    runtime.block_on(async {
        let app = app().await;
        // The tick takes the latest season first, so the one that goes
        // through is its last
        let due = ["2000-01-01"];
        season(&app, ("autumn", 2099), "Europe/Stockholm", &due).await;
        command(
            &app,
            &["seasons", "add", "--half", "spring", "--year", "2099"],
        )
        .await;
        plan(&app, "VT-99", &due).await;
        season(&app, ("autumn", 2098), "Europe/Stockholm", &due).await;
        season(&app, ("spring", 2098), "Europe/Stockholm", &due).await;
        // A sync of HT-98 is running: here the test holds its lock
        let ctx = app.system_context();
        let mut syncing = ctx.db().begin().await.unwrap();
        let id = named(&app, "HT-98").await.id;
        assert!(repo::lock_sync(&mut syncing, id).await.unwrap());
        let ticked = run_due(&ctx, at("2098-01-01T12:00:00Z"), |season| {
            let fails = season.name == "HT-99";
            async move {
                match fails {
                    true => Err("the server is away".to_string()),
                    false => Ok(calendar(&[])),
                }
            }
        })
        .await;
        let mut got = Vec::new();
        for name in ["HT-99", "VT-99", "HT-98", "VT-98"] {
            got.push(state(&app, name).await);
        }
        let ran = |status: &str, result: &str| {
            (
                vec![format!("2000-01-01{status}")],
                vec![format!("schedule no user {result}")],
            )
        };
        let left = (vec!["2000-01-01".to_string()], Vec::new());
        assert_eq!(
            (ticked, got),
            (
                Ok(()),
                vec![
                    ran(" (failed)", "failed"),
                    left.clone(),
                    left,
                    ran(" (done)", "ok")
                ]
            )
        );
    });
    let lines = String::from_utf8(logged.0.lock().unwrap().clone()).unwrap();
    for (season, why) in [
        ("VT-99", "the season has no source"),
        ("HT-98", "a sync is already running"),
    ] {
        assert!(
            lines
                .lines()
                .any(|line| line.contains(season) && line.contains(why)),
            "{season}: {lines}"
        );
    }
}

#[test]
fn a_sync_whose_dates_cannot_be_settled_leaves_no_run_and_makes_the_tick_err() {
    run(async {
        let app = app().await;
        season(&app, ("autumn", 2098), "Europe/Stockholm", &["2000-01-01"]).await;
        season(&app, ("spring", 2098), "Europe/Stockholm", &["2000-01-01"]).await;
        let id = named(&app, "HT-98").await.id;
        let ctx = app.system_context();
        for statement in [
            "CREATE FUNCTION games.refuse() RETURNS trigger LANGUAGE plpgsql
             AS $$ BEGIN RAISE EXCEPTION 'refused by the test'; END $$"
                .to_string(),
            format!(
                "CREATE TRIGGER refuse BEFORE UPDATE ON games.planned_sync FOR EACH ROW
                 WHEN (NEW.season_id = {id}) EXECUTE FUNCTION games.refuse()"
            ),
        ] {
            sqlx::query(&statement).execute(ctx.db()).await.unwrap();
        }
        let ticked = tick(&app, "2098-01-01T12:00:00Z", Ok(calendar(&["a"]))).await;
        let refused = state(&app, "HT-98").await;
        let games = named(&app, "HT-98").await.games;
        assert_eq!(
            (ticked, refused, games, state(&app, "VT-98").await.0),
            (
                Err("could not sync HT-98".to_string()),
                (vec!["2000-01-01".to_string()], Vec::new()),
                0,
                vec!["2000-01-01 (done)".to_string()]
            )
        );
    });
}

#[test]
fn dates_changed_and_a_season_deleted_while_the_tick_fetches_are_left_as_the_admin_put_them() {
    run(async {
        let app = app().await;
        let due = ["2000-01-01", "2000-02-01"];
        season(&app, ("autumn", 2098), "Europe/Stockholm", &due).await;
        season(&app, ("spring", 2098), "Europe/Stockholm", &due).await;
        let admin = &app;
        // While HT-98 is fetched, one of its dates goes, another comes and
        // the season that was next is deleted
        let ticked = run_due(
            &app.system_context(),
            at("2098-01-01T12:00:00Z"),
            |_| async move {
                plan(admin, "HT-98", &["2000-02-01", "2000-03-01"]).await;
                command(admin, &["seasons", "remove", "VT-98", "--yes"]).await;
                Ok(calendar(&["a"]))
            },
        )
        .await;
        let left = api::seasons(&app.system_context()).await.unwrap().len();
        assert_eq!(
            (ticked, state(&app, "HT-98").await, left),
            (
                Ok(()),
                (
                    vec!["2000-02-01 (done)".to_string(), "2000-03-01".to_string()],
                    vec!["schedule no user ok".to_string()]
                ),
                1
            )
        );
    });
}

#[test]
fn a_season_that_is_over_is_synced_with_nothing_to_change_and_its_date_is_done() {
    run(async {
        let app = app().await;
        season(&app, ("autumn", 2098), "Europe/Stockholm", &["2098-07-01"]).await;
        let feed = calendar(&["a"]);
        tick(&app, "2098-07-01T12:00:00Z", Ok(feed)).await.unwrap();
        plan(&app, "HT-98", &["2099-03-01"]).await;
        // More than 30 days after the season: the window is empty, so the
        // games it has no longer see in the feed are left
        tick(&app, "2099-03-01T12:00:00Z", Ok(calendar(&[])))
            .await
            .unwrap();
        let season = named(&app, "HT-98").await;
        let done = state(&app, "HT-98").await.0;
        assert_eq!((done[1].as_str(), season.games), ("2099-03-01 (done)", 1));
    });
}

#[test]
fn a_scheduled_sync_is_in_the_run_log_without_a_user_and_not_in_the_audit_log() {
    run(async {
        let app = app().await;
        season(&app, ("autumn", 2098), "Europe/Stockholm", &["2098-07-01"]).await;
        let entries = "SELECT action FROM skali.audit_log ORDER BY id";
        let ctx = app.system_context();
        let audited = || sqlx::query_scalar::<_, String>(entries).fetch_all(ctx.db());
        let before = audited().await.unwrap();
        tick(&app, "2098-07-01T12:00:00Z", Ok(calendar(&["a"])))
            .await
            .unwrap();
        let printed = app.command(ADMIN, &["runs", "HT-98"]).await.unwrap();
        assert_eq!(
            (printed.as_str(), audited().await.unwrap()),
            (
                "2098-07-01 14:00  schedule  ok: 1 added, 0 updated, 0 cancelled, 0 deleted",
                before
            )
        );
    });
}
