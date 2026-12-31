//! What the integration tests of the calendar share.

use chrono::NaiveDate;
use skali_module_api::serde_json::{json, Value};
use skali_testing::{Caller, TestApp};
use tile_teams_api::{Coach, Roster, Team};

pub const ADMIN: &str = "admin@club.example";
/// Nothing listens there, and it holds a key that must not be shown.
pub const URL: &str = "https://127.0.0.1:1/feed.ics?key=private-key";

/// A team of the `teams` module, with these coaches, linked to no user.
#[allow(dead_code)] // Not every test binary uses it
pub fn team(id: i64, name: &str, coaches: &[&str]) -> Team {
    Team {
        id,
        name: name.to_string(),
        group: String::new(),
        coaches: coaches
            .iter()
            .map(|coach| Coach {
                name: coach.to_string(),
                user: None,
            })
            .collect(),
    }
}

/// The accounts of the users that coaches are linked to, each an id and a name.
/// A linked coach is offered under the name of their user.
#[allow(dead_code)] // Not every test binary uses it
pub async fn accounts(app: &TestApp, users: &[(i64, &str)]) {
    for (id, name) in users {
        skali_module_api::sqlx::query(
            "INSERT INTO skali.users (id, email, display_name) OVERRIDING SYSTEM VALUE
             VALUES ($1, 'user' || $1 || '@club.example', $2)",
        )
        .bind(id)
        .bind(name)
        .execute(app.db())
        .await
        .unwrap();
    }
}

/// The calendar in a build where `teams` has these teams.
#[allow(dead_code)] // Not every test binary uses it
pub async fn with_teams(teams: Vec<Team>) -> TestApp {
    TestApp::with_offer(tile_calendar::module(), Roster, teams).await
}

/// The calendar in a build where `teams` has a team, so that it can be synced.
#[allow(dead_code)] // Not every test binary uses it
pub async fn calendar() -> TestApp {
    with_teams(vec![team(1, "F11", &[])]).await
}

/// [`calendar`], and its admin.
#[allow(dead_code)] // Not every test binary uses it
pub async fn app() -> (TestApp, Caller) {
    let app = calendar().await;
    let admin = app.admin().await;
    (app, admin)
}

/// A source as the form sends it.
#[allow(dead_code)] // Not every test binary sends one
pub fn source(name: &str) -> Value {
    json!({ "name": name, "kind": "svenskalag", "url": URL })
}

/// A calendar file; `with` gives one with a match in August 2098 for each uid.
pub struct Feed(pub std::path::PathBuf);

impl Feed {
    #[allow(dead_code)] // Not every test binary uses it
    pub fn with(uids: &[&str]) -> Feed {
        let events: String = uids
            .iter()
            .map(|uid| {
                format!(
                    "BEGIN:VEVENT\nUID:{uid}\nSUMMARY:Match // F11\n\
                     DTSTART:20980810T100000\nDESCRIPTION:Words of Kim Example\nEND:VEVENT\n"
                )
            })
            .collect();
        Feed::of(&events)
    }

    /// A calendar file with these `VEVENT`s.
    pub fn of(events: &str) -> Feed {
        static COUNT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let count = COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let file =
            std::env::temp_dir().join(format!("skali-calendar-{}-{count}.ics", std::process::id()));
        std::fs::write(&file, format!("BEGIN:VCALENDAR\n{events}END:VCALENDAR\n")).unwrap();
        Feed(file)
    }

    pub fn path(&self) -> &str {
        self.0.to_str().unwrap()
    }
}

impl Drop for Feed {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// P12 and F11.
#[allow(dead_code)] // Not every test binary uses it
pub const TWO: [(&str, &str, &str); 2] = [("P12", "10", "North IF"), ("F11", "13", "South BK")];

/// Next weekend's home games, all on the Saturday, each a team, an hour and an
/// opponent. Answers the Saturday and the ids of their rows.
#[allow(dead_code)]
pub async fn next_weekend(app: &TestApp, games: &[(&str, &str, &str)]) -> (NaiveDate, Vec<String>) {
    let admin = app.admin().await;
    let weekend = app.get(&admin, "/weekend-post/weekend").await.body;
    let saturday: NaiveDate = weekend["saturday"].as_str().unwrap().parse().unwrap();
    let ids = games_on(app, saturday, games).await;
    (saturday, ids)
}

/// Stores `games` on the Saturday `saturday` and saves the home venue.
/// Answers the ids of the rows of the page's weekend.
async fn games_on(app: &TestApp, saturday: NaiveDate, games: &[(&str, &str, &str)]) -> Vec<String> {
    let admin = app.admin().await;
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
    let feed = Feed::of(&events);
    for command in [
        &[
            "source",
            "add",
            "club",
            "--url",
            URL,
            "--team-suffix",
            "Example Club",
        ][..],
        &["sync", "club", "--file", feed.path()],
    ] {
        app.command(ADMIN, command).await.unwrap();
    }
    let venues = json!({ "home_venues": ["sport hall"] });
    app.send(&admin, "PUT", "/admin/weekend-post/settings", venues)
        .await;
    let post = app.get(&admin, "/weekend-post").await.body;
    // None when the games are on a later weekend than the page's
    post["days"][0]["rows"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|row: &Value| row["id"].as_str().unwrap().to_string())
        .collect()
}
