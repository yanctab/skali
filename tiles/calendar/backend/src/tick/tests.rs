//! The tick on a test database, fed with made-up text, with "now" given.

use skali_module_api::serde_json::json;
use skali_module_api::Mail;
use skali_testing::{run, TestApp};

use super::*;
use crate::repo;

const ADMIN: &str = "admin@club.example";
const URL: &str = "https://calendar.example/feed.ics";

#[test]
fn every_source_that_syncs_daily_is_synced_once_by_the_schedule() {
    run(async {
        let app = TestApp::new(crate::module()).await;
        app.admin().await;
        for (name, daily) in [("a", "true"), ("b", "false"), ("c", "true")] {
            let add = ["source", "add", name, "--url", URL, "--sync-daily", daily];
            app.command(ADMIN, &add).await.unwrap();
        }
        let ctx = app.system_context().await;
        let now = "2098-08-01T03:00:00Z".parse().unwrap();
        run_due(&ctx, now, |_| async {
            Ok(b"BEGIN:VCALENDAR\nEND:VCALENDAR\n".to_vec())
        })
        .await
        .unwrap();
        let mut runs = Vec::new();
        for source in api::sources(&ctx).await.unwrap() {
            let of_source = repo::runs(ctx.db(), source.id, None).await.unwrap();
            let said = of_source.iter().map(|run| {
                let user = run.actor_user_id.map_or("no user", |_| "a user");
                format!("{} {user} {}", run.trigger, run.result.as_str())
            });
            runs.push((source.name, said.collect::<Vec<_>>()));
        }
        let synced = vec!["schedule no user ok".to_string()];
        assert_eq!(
            runs,
            [
                ("a".to_string(), synced.clone()),
                ("b".to_string(), vec![]),
                ("c".to_string(), synced)
            ]
        );
    });
}

/// The calendar with a source, a home venue and one address on the mail's
/// list, and the weekly mail on. The mail's weekday is Sunday.
async fn mailing() -> TestApp {
    let app = TestApp::new(crate::module()).await;
    let admin = app.admin().await;
    let add = [
        "source",
        "add",
        "club",
        "--url",
        URL,
        "--team-suffix",
        "Example Club",
    ];
    app.command(ADMIN, &add).await.unwrap();
    let venues = json!({ "home_venues": ["sport hall"] });
    app.send(&admin, "PUT", "/admin/weekend-post/settings", venues)
        .await;
    let address = json!({ "address": "ann@club.example" });
    app.send(
        &admin,
        "POST",
        "/admin/weekend-post/mail/recipients",
        address,
    )
    .await;
    let on = json!({ "enabled": true });
    app.send(&admin, "PUT", "/admin/weekend-post/mail", on)
        .await;
    app
}

/// Home games on the weekends of 16–17 and 23–24 August 2098, each against a
/// team of its own.
fn home_games() -> Vec<u8> {
    let events: String = [
        ("20980816T100000", "North IF", "P12"),
        ("20980817T130000", "South BK", "F11"),
        ("20980823T100000", "East SK", "P12"),
    ]
    .iter()
    .map(|(starts, opponent, team)| {
        format!(
            "BEGIN:VEVENT\nUID:{opponent}\n\
             SUMMARY:Match: Example Club - {opponent} // {team} Example Club\n\
             DTSTART;TZID=Europe/Stockholm:{starts}\nLOCATION:Sport Hall\nEND:VEVENT\n"
        )
    })
    .collect();
    format!("BEGIN:VCALENDAR\n{events}END:VCALENDAR\n").into_bytes()
}

/// A tick at `now`, after which the mails sent so far are answered.
async fn tick_at(app: &TestApp, now: &str) -> Vec<Mail> {
    let ctx = app.system_context().await;
    run_due(&ctx, now.parse().unwrap(), |_| async { Ok(home_games()) })
        .await
        .unwrap();
    app.outbox()
}

/// 10 August 2098 is a Sunday.
#[test]
fn the_post_is_mailed_from_the_weekday_until_the_weekend_starts() {
    run(async {
        let on_time = mailing().await;
        let before = tick_at(&on_time, "2098-08-09T12:00:00Z").await.len();
        // Sunday in Stockholm, still Saturday in UTC
        let on_the_day = tick_at(&on_time, "2098-08-09T22:30:00Z").await.len();
        let late = mailing().await;
        let missed = tick_at(&late, "2098-08-12T03:00:00Z").await.len();
        let too_late = mailing().await;
        let started = tick_at(&too_late, "2098-08-16T03:00:00Z").await.len();
        assert_eq!((before, on_the_day, missed, started), (0, 1, 1, 0));
    });
}

#[test]
fn the_same_weekend_is_mailed_once_also_by_two_ticks_at_the_same_time() {
    run(async {
        let app = mailing().await;
        let sunday = "2098-08-10T03:00:00Z";
        tokio::join!(tick_at(&app, sunday), tick_at(&app, sunday));
        let sent = tick_at(&app, "2098-08-11T03:00:00Z").await.len();
        assert_eq!(sent, 1);
    });
}

#[test]
fn nothing_is_mailed_while_the_mail_is_off() {
    run(async {
        let app = mailing().await;
        let admin = app.admin().await;
        let off = json!({ "enabled": false });
        app.send(&admin, "PUT", "/admin/weekend-post/mail", off)
            .await;
        let sent = tick_at(&app, "2098-08-10T03:00:00Z").await;
        assert_eq!(sent, []);
    });
}
