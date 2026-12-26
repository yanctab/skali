//! The calendar tells times in skali's one timezone (ADR 0030).

mod common;

use chrono::{TimeDelta, Utc};
use chrono_tz::{Europe::Stockholm, Pacific, Tz};
use common::{app, source, Feed, ADMIN, URL};
use skali_module_api::serde_json::{json, Value};
use skali_testing::run;

#[test]
fn a_feeds_local_times_are_read_in_skalis_zone_and_utc_times_stay_as_they_are() {
    run(async {
        let (app, admin) = app().await;
        app.set_timezone("Pacific/Auckland").await;
        app.send(&admin, "POST", "/admin/sources", source("club"))
            .await;
        let feed = Feed::of(
            "BEGIN:VEVENT\nUID:local\nSUMMARY:Local // F11\nDTSTART:20980815T100000\n\
             END:VEVENT\n\
             BEGIN:VEVENT\nUID:utc\nSUMMARY:Utc // F11\nDTSTART:20980816T100000Z\n\
             END:VEVENT\n",
        );
        app.command(ADMIN, &["sync", "club", "--file", feed.path()])
            .await
            .unwrap();

        let listed = app.get(&admin, "/events?from=2098-08-01").await.body;
        let starts: Vec<&Value> = listed["events"]
            .as_array()
            .unwrap()
            .iter()
            .map(|event| &event["starts_at"])
            .collect();
        assert_eq!(
            starts,
            ["2098-08-15T10:00:00+12:00", "2098-08-16T22:00:00+12:00"]
        );
    });
}

/// A zone whose date is not the one of Stockholm right now, so that "today"
/// tells them apart at any hour.
fn another_day() -> Tz {
    let date = |zone: Tz| Utc::now().with_timezone(&zone).date_naive();
    match date(Pacific::Kiritimati) == date(Stockholm) {
        true => Pacific::Pago_Pago,
        false => Pacific::Kiritimati,
    }
}

#[test]
fn today_and_next_weekend_follow_skalis_zone() {
    run(async {
        let (app, admin) = app().await;
        let zone = another_day();
        app.set_timezone(zone.name()).await;
        app.command(ADMIN, &["source", "add", "club", "--url", URL])
            .await
            .unwrap();
        // Today: the sync window starts 30 days before it
        let empty = Feed::of("");
        let dry = app
            .command(
                ADMIN,
                &[
                    "sync",
                    "club",
                    "--file",
                    empty.path(),
                    "--dry-run",
                    "--json",
                ],
            )
            .await
            .unwrap();
        let dry: Value = skali_module_api::serde_json::from_str(&dry).unwrap();
        let today = Utc::now().with_timezone(&zone).date_naive();
        assert_eq!(dry["from"], json!(today - TimeDelta::days(30)));

        // The post's venues are those of the games from today on
        for (venue, date) in [
            ("Yesterday Hall", today.pred_opt()),
            ("Today Hall", Some(today)),
        ] {
            let date = date.unwrap();
            let game = json!({
                "kind": "match", "title": "Match", "venue": venue,
                "starts_at": format!("{date}T12:00"), "ends_at": format!("{date}T13:00")
            });
            app.send(&admin, "POST", "/events", game).await;
        }
        let venues = app.get(&admin, "/admin/weekend-post/venues").await.body;
        assert_eq!(
            venues["venues"],
            json!([{ "venue": "Today Hall", "count": 1 }])
        );

        // Next weekend: a game just after its first midnight is on its first day
        app.set_timezone("Pacific/Auckland").await;
        let weekend = app.get(&admin, "/weekend-post/weekend").await.body;
        let saturday = weekend["saturday"].as_str().unwrap().replace('-', "");
        let feed = Feed::of(&format!(
            "BEGIN:VEVENT\nUID:a\nSUMMARY:Match: Example Club - North IF // F11\n\
             DTSTART:{saturday}T003000\nLOCATION:Sport Hall\nEND:VEVENT\n"
        ));
        app.command(ADMIN, &["sync", "club", "--file", feed.path()])
            .await
            .unwrap();
        let venues = json!({ "home_venues": ["sport hall"] });
        app.send(&admin, "PUT", "/admin/weekend-post/settings", venues)
            .await;
        let post = app.get(&admin, "/weekend-post").await.body;
        let first = format!("{}T00:30", weekend["saturday"].as_str().unwrap());
        let listed = post["days"][0]["rows"][0]["starts_at"].as_str();
        assert!(
            listed.is_some_and(|starts| starts.starts_with(&first)),
            "{post}"
        );
    });
}

#[test]
fn an_event_added_by_hand_and_the_run_log_are_told_in_skalis_zone() {
    run(async {
        let (app, admin) = app().await;
        app.set_timezone("Pacific/Auckland").await;
        let event = json!({
            "kind": "event", "title": "Meeting",
            "starts_at": "2098-08-15T10:00", "ends_at": "2098-08-15T11:00"
        });
        let added = app.send(&admin, "POST", "/events", event).await.body;
        app.send(&admin, "POST", "/admin/sources", source("club"))
            .await;
        let empty = Feed::of("");
        app.command(ADMIN, &["sync", "club", "--file", empty.path()])
            .await
            .unwrap();
        let synced = app.get(&admin, "/sync/sources/1").await.body;
        let started = synced["runs"][0]["started_at"].as_str().unwrap();
        let now = Utc::now().with_timezone(&Pacific::Auckland);
        assert_eq!(
            (
                added["starts_at"].as_str(),
                started.ends_with(&now.format("%:z").to_string())
            ),
            (Some("2098-08-15T10:00:00+12:00"), true),
            "{started}"
        );
    });
}

#[test]
fn a_source_has_no_timezone_of_its_own() {
    run(async {
        let (app, admin) = app().await;
        let added = app
            .send(&admin, "POST", "/admin/sources", source("club"))
            .await;
        let option = app
            .command(
                ADMIN,
                &["source", "edit", "club", "--timezone", "Europe/Helsinki"],
            )
            .await;
        assert_eq!((added.body.get("timezone"), option.is_err()), (None, true));
    });
}

/// A reader who is no admin cannot read skali's settings, and the page needs
/// the zone to know what day it is there.
#[test]
fn each_view_tells_the_zone_to_its_own_readers() {
    run(async {
        let (app, _) = app().await;
        app.set_timezone("Pacific/Auckland").await;
        let mut told = Vec::new();
        for (email, tile, path) in [
            ("cal@club.example", "calendar", "/timezone"),
            ("tea@club.example", "team-calendar", "/team/timezone"),
            ("gus@club.example", "games", "/games/timezone"),
        ] {
            let user = app.user(email).await;
            app.grant_to_user(tile, email).await;
            told.push(app.get(&user, path).await.body);
        }
        let auckland = json!({ "timezone": "Pacific/Auckland" });
        assert_eq!(told, [auckland.clone(), auckland.clone(), auckland]);
    });
}
