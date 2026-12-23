//! The tick on a test database, fed with made-up text, with "now" given.

use chrono::{DateTime, Utc};
use skali_testing::{run, TestApp};

use super::*;
use crate::api;
use crate::sync::{By, Trigger};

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
