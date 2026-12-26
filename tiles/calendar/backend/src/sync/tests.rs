//! Syncs on a test database, fed with made-up text, with "now" given.

use chrono::{DateTime, Utc};
use chrono_tz::Europe::Stockholm;
use skali_module_api::sqlx;
use skali_testing::{record_logs, run, TestApp};

use super::*;
use crate::api;

const ADMIN: &str = "admin@club.example";
const URL: &str = "https://calendar.example/feed.ics";

/// An app with a source of each name.
async fn app_with(names: &[&str]) -> TestApp {
    let app = TestApp::new(crate::module()).await;
    app.admin().await;
    for name in names {
        app.command(ADMIN, &["source", "add", name, "--url", URL])
            .await
            .unwrap();
    }
    app
}

async fn source(app: &TestApp, name: &str) -> SourceRecord {
    let sources = api::sources(&app.system_context().await).await.unwrap();
    let found = sources.into_iter().find(|source| source.name == name);
    found.expect("the source")
}

fn at(instant: &str) -> DateTime<Utc> {
    instant.parse().unwrap()
}

/// A calendar with a match for each uid, on the day.
fn calendar(events: &[(&str, &str)]) -> Vec<u8> {
    let events: String = events
        .iter()
        .map(|(uid, day)| {
            format!(
                "BEGIN:VEVENT\nUID:{uid}\nSUMMARY:Match // F11\nDTSTART:{day}T100000\n\
                 DESCRIPTION:Bring the words of Kim Example\nEND:VEVENT\n"
            )
        })
        .collect();
    format!("BEGIN:VCALENDAR\n{events}END:VCALENDAR\n").into_bytes()
}

async fn sync_at(app: &TestApp, name: &str, now: &str, feed: Vec<u8>) -> Run {
    let by = By {
        trigger: Trigger::Cli,
        actor: None,
        confirmed: false,
    };
    let source = source(app, name).await;
    let ctx = app.system_context().await;
    sync(
        ctx.db(),
        &source,
        async { Ok(feed) },
        by,
        at(now),
        Stockholm,
    )
    .await
    .unwrap()
}

/// The uids of a source's imported events, the earliest first.
async fn uids(app: &TestApp, name: &str) -> Vec<String> {
    let id = source(app, name).await.id;
    let ctx = app.system_context().await;
    let stored = repo::imported_events(ctx.db(), id, Stockholm)
        .await
        .unwrap();
    stored
        .into_iter()
        .map(|stored| stored.event.source_ref)
        .collect()
}

#[test]
fn a_sync_keeps_stored_events_from_before_the_window() {
    run(async {
        let app = app_with(&["club"]).await;
        let feed = calendar(&[("old", "20980110"), ("new", "20980810")]);
        sync_at(&app, "club", "2098-01-01T12:00:00Z", feed).await;
        let feed = calendar(&[("new", "20980810")]);
        let ran = sync_at(&app, "club", "2098-06-01T12:00:00Z", feed).await;
        assert_eq!(
            (ran.result, ran.counts.deleted, uids(&app, "club").await),
            (Outcome::Ok, 0, vec!["old".to_string(), "new".to_string()])
        );
    });
}

/// Adds a manual event, which nothing can do yet but the database.
async fn add_manual(app: &TestApp, title: &str) {
    sqlx::query(
        "INSERT INTO calendar.event (origin, kind, status, team, title, starts_at, ends_at,
             all_day, gathers_at, venue, description)
         VALUES ('manual', 'match', 'scheduled', 'F11', $1, '2098-08-10T08:00Z',
             '2098-08-10T09:00Z', false, '2098-08-10T08:00Z', '', '')",
    )
    .bind(title)
    .execute(app.db())
    .await
    .unwrap();
}

async fn manual_titles(app: &TestApp) -> Vec<String> {
    sqlx::query_scalar("SELECT title FROM calendar.event WHERE origin = 'manual' ORDER BY title")
        .fetch_all(app.db())
        .await
        .unwrap()
}

#[test]
fn manual_events_are_neither_touched_nor_counted_by_the_guard() {
    run(async {
        let app = app_with(&["club", "other"]).await;
        let now = "2098-08-01T12:00:00Z";
        let feed = calendar(&[("a", "20980810"), ("b", "20980811")]);
        sync_at(&app, "club", now, feed.clone()).await;
        sync_at(&app, "other", now, feed).await;
        add_manual(&app, "one").await;
        add_manual(&app, "two").await;
        // Both of the source's two, though only two of the six stored
        let ran = sync_at(&app, "club", now, calendar(&[])).await;
        assert_eq!(
            (
                ran.result,
                ran.counts.deleted,
                manual_titles(&app).await,
                uids(&app, "club").await.len(),
                uids(&app, "other").await.len(),
            ),
            (
                Outcome::Stopped,
                2,
                vec!["one".to_string(), "two".to_string()],
                2,
                2
            )
        );
    });
}

#[test]
fn half_of_the_events_may_be_deleted_and_manual_ones_stay() {
    run(async {
        let app = app_with(&["club"]).await;
        let now = "2098-08-01T12:00:00Z";
        let feed = calendar(&[("a", "20980810"), ("b", "20980811")]);
        sync_at(&app, "club", now, feed).await;
        add_manual(&app, "one").await;
        let ran = sync_at(&app, "club", now, calendar(&[("a", "20980810")])).await;
        assert_eq!(
            (
                ran.counts.deleted,
                uids(&app, "club").await,
                manual_titles(&app).await
            ),
            (1, vec!["a".to_string()], vec!["one".to_string()])
        );
    });
}

#[test]
fn a_description_is_stored_and_never_logged() {
    let logs = record_logs();
    run(async {
        let app = app_with(&["club"]).await;
        let feed = calendar(&[("a", "20980810")]);
        sync_at(&app, "club", "2098-08-01T12:00:00Z", feed).await;
        let id = source(&app, "club").await.id;
        let ctx = app.system_context().await;
        let stored = repo::imported_events(ctx.db(), id, Stockholm)
            .await
            .unwrap();
        assert_eq!(
            (
                stored[0].event.description.as_str(),
                logs.text().contains("Kim Example"),
                format!("{:?}", stored[0]).contains("Kim Example"),
            ),
            ("Bring the words of Kim Example", false, false)
        );
    });
}
