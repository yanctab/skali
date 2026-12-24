//! What the tests of the weekend post share: games of next weekend.

use chrono::{Datelike, NaiveDate};
use skali_module_api::serde_json::{json, Value};
use skali_testing::TestApp;

const ADMIN: &str = "admin@club.example";
const SETTINGS: &str = "/admin/weekend-post/settings";

/// P12 and F11.
pub const TWO: [(&str, &str, &str); 2] = [("P12", "10", "North IF"), ("F11", "13", "South BK")];

/// Next weekend's home games, all on the Saturday, each a team, an hour and an
/// opponent. Answers the Saturday and the ids of their rows.
pub async fn next_weekend(app: &TestApp, games: &[(&str, &str, &str)]) -> (NaiveDate, Vec<String>) {
    let admin = app.admin().await;
    let weekend = app.get(&admin, "/weekend-post/weekend").await.body;
    let saturday: NaiveDate = weekend["saturday"].as_str().unwrap().parse().unwrap();
    let events: String = games
        .iter()
        .map(|(team, hour, opponent)| {
            format!(
                "BEGIN:VEVENT\nUID:{team}\n\
                 SUMMARY:Match: Example Club - {opponent} // {team} Example Club\n\
                 DTSTART;TZID=Europe/Stockholm:{}T{hour}0000\nLOCATION:Sport Hall\nEND:VEVENT\n",
                saturday.format("%Y%m%d")
            )
        })
        .collect();
    let file = std::env::temp_dir().join(format!(
        "skali-post-text-{}-{:?}.ics",
        std::process::id(),
        std::thread::current().id()
    ));
    std::fs::write(&file, format!("BEGIN:VCALENDAR\n{events}END:VCALENDAR\n")).unwrap();
    let (half, short) = if saturday.month() <= 6 {
        ("spring", "VT")
    } else {
        ("autumn", "HT")
    };
    let year = saturday.year().to_string();
    let name = format!("{short}-{:02}", saturday.year() % 100);
    for command in [
        &["seasons", "add", "--half", half, "--year", &year][..],
        &[
            "seasons",
            "set-source",
            &name,
            "--url",
            "https://calendar.example/feed.ics",
            "--team-suffix",
            "Example Club",
        ],
        &["sync", &name, "--file", file.to_str().unwrap()],
    ] {
        app.command(ADMIN, command).await.unwrap();
    }
    std::fs::remove_file(file).unwrap();
    let venues = json!({ "home_venues": ["sport hall"] });
    app.send(&admin, "PUT", SETTINGS, venues).await;
    let post = app.get(&admin, "/weekend-post").await.body;
    let ids = post["days"][0]["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row: &Value| row["id"].as_str().unwrap().to_string())
        .collect();
    (saturday, ids)
}
