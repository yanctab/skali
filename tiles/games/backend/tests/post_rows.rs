//! The weekend post's home venues and next weekend's rows, through skali's
//! real router.

use chrono::{Datelike, NaiveDate, TimeDelta, Utc};
use chrono_tz::Europe::Stockholm;

use skali_module_api::serde_json::{json, Value};
use skali_testing::{run, Caller, TestApp};

const ADMIN: &str = "admin@club.example";
const SETTINGS: &str = "/admin/weekend-post/settings";
const VENUES: &str = "/admin/weekend-post/venues";

fn today() -> NaiveDate {
    Utc::now().with_timezone(&Stockholm).date_naive()
}

/// A match of `team` against `opponent` at 10:00 of `date`.
fn event(uid: &str, date: NaiveDate, team: &str, opponent: &str, venue: &str) -> String {
    format!(
        "BEGIN:VEVENT\nUID:{uid}\n\
         SUMMARY:Match: Example Club - {opponent} // {team} Example Club\n\
         DTSTART;TZID=Europe/Stockholm:{}T100000\nLOCATION:{venue}\nEND:VEVENT\n",
        date.format("%Y%m%d")
    )
}

/// Stores the events, in the seasons around today: each takes those of its
/// own half year.
async fn stored(app: &TestApp, events: &str) {
    let file = std::env::temp_dir().join(format!(
        "skali-post-rows-{}-{:?}.ics",
        std::process::id(),
        std::thread::current().id()
    ));
    std::fs::write(&file, format!("BEGIN:VCALENDAR\n{events}END:VCALENDAR\n")).unwrap();
    let path = file.to_str().unwrap();
    let mut seasons: Vec<(&str, String, String)> = [-7, 0, 70]
        .map(|days| today() + TimeDelta::days(days))
        .map(|date| {
            let (half, short) = if date.month() <= 6 {
                ("spring", "VT")
            } else {
                ("autumn", "HT")
            };
            let name = format!("{short}-{:02}", date.year() % 100);
            (half, date.year().to_string(), name)
        })
        .to_vec();
    seasons.dedup();
    for (half, year, name) in &seasons {
        for command in [
            &["seasons", "add", "--half", half, "--year", year][..],
            &[
                "seasons",
                "set-source",
                name,
                "--url",
                "https://calendar.example/feed.ics",
                "--team-suffix",
                "Example Club",
            ],
            &["sync", name, "--file", path],
        ] {
            app.command(ADMIN, command).await.unwrap();
        }
    }
    std::fs::remove_file(file).unwrap();
}

async fn save_venues(app: &TestApp, admin: &Caller, venues: Value) {
    let body = json!({ "home_venues": venues });
    let answer = app.send(admin, "PUT", SETTINGS, body).await;
    assert_eq!(answer.status, 200, "{}", answer.body);
}

#[test]
fn the_saved_venues_are_tidied_and_the_coming_venues_are_counted() {
    run(async {
        let app = TestApp::new(tile_games::module()).await;
        let admin = app.admin().await;
        let on = |days| today() + TimeDelta::days(days);
        let events = [
            event("a", on(0), "P12", "North IF", "Sport Hall"),
            event("b", on(56), "F11", "South BK", "Sport Hall"),
            event("c", on(10), "P12", "East IK", "Away Arena"),
            event("d", on(57), "P12", "West IK", "Far Hall"),
            event("e", on(-1), "F11", "West IK", "Old Hall"),
        ];
        stored(&app, &events.concat()).await;

        save_venues(
            &app,
            &admin,
            json!([" Sport Hall ", "", "sport  hall", "  ", "Gym"]),
        )
        .await;
        let saved = app.get(&admin, SETTINGS).await.body;
        let coming = app.get(&admin, VENUES).await.body;

        assert_eq!(
            (saved, coming),
            (
                json!({ "home_venues": ["Sport Hall", "Gym"] }),
                json!({ "venues": [
                    { "venue": "Sport Hall", "count": 2 },
                    { "venue": "Away Arena", "count": 1 },
                ] })
            )
        );
    });
}

#[test]
fn next_weekends_home_games_are_answered_as_rows() {
    run(async {
        let app = TestApp::new(tile_games::module()).await;
        let admin = app.admin().await;
        let weekend = app.get(&admin, "/weekend-post/weekend").await.body;
        let saturday: NaiveDate = weekend["saturday"].as_str().unwrap().parse().unwrap();
        let cancelled = event("c", saturday, "P14", "East IK", "Sport Hall")
            .replace("END:VEVENT", "STATUS:CANCELLED\nEND:VEVENT");
        // One internal game, as the calendar has it once for each team
        let internal = ["F11", "P12"].map(|team| {
            event(team, saturday, team, "North IF", "Sport Hall")
        });
        let events = [internal.concat(), cancelled];
        stored(&app, &events.concat()).await;
        save_venues(&app, &admin, json!(["sport hall"])).await;

        let mut answer = app.get(&admin, "/weekend-post").await.body;

        // The ids are the database's: only their shape is known
        let id = answer["days"][0]["rows"][0]["id"].take();
        let ids = id.as_str().map(|id| id.split('+').count());
        let starts_at = answer["days"][0]["rows"][0]["starts_at"].take();
        let ten = format!("{saturday}T10:00:00");
        assert!(starts_at.as_str().unwrap().starts_with(&ten), "{starts_at}");
        assert_eq!(
            (ids, answer),
            (
                Some(2),
                json!({
                    "saturday": weekend["saturday"],
                    "sunday": weekend["sunday"],
                    "days": [{ "date": weekend["saturday"], "rows": [{
                        "id": null,
                        "starts_at": null,
                        "venue": "Sport Hall",
                        "opponent": null,
                        "chips": ["F11", "P12"],
                        "series": null,
                    }] }],
                    "left_out": { "cancelled": 1, "all_day": 0 },
                    "venues_set": true,
                })
            )
        );
    });
}

#[test]
fn the_rows_take_games_post_and_the_settings_and_venues_games_configure() {
    run(async {
        let app = TestApp::new(tile_games::module()).await;
        let bob = app.user("bob@club.example").await;
        let visitor = app.anonymous();
        let ungranted = [
            app.get(&visitor, "/weekend-post").await.status,
            app.get(&bob, "/weekend-post").await.status,
        ];
        app.grant_to_user("weekend-post", "bob@club.example").await;
        let granted = [
            app.get(&bob, "/weekend-post").await.status,
            app.get(&bob, SETTINGS).await.status,
            app.send(&bob, "PUT", SETTINGS, json!({ "home_venues": [] }))
                .await
                .status,
            app.get(&bob, VENUES).await.status,
        ];

        assert_eq!((ungranted, granted), ([401, 403], [200, 403, 403, 403]));
    });
}
