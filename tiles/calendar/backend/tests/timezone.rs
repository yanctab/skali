//! The calendar tells times in skali's one timezone (ADR 0030).

mod common;

use common::{app, source, Feed, ADMIN};
use skali_module_api::serde_json::Value;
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
