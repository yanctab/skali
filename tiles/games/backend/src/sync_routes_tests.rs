//! Sync now through skali's real router, the calendar coming from the test
//! server.

use skali_module_api::serde_json::Value;
use skali_testing::{json, run, Caller, TestApp};

use crate::fetch::tests::{calendar_answer, Server};

const ADMIN: &str = "admin@club.example";
const USER: &str = "sam@club.example";

/// A calendar with a match for each uid, far ahead.
fn calendar(uids: &[&str]) -> Vec<u8> {
    let events: String = uids
        .iter()
        .map(|uid| {
            format!(
                "BEGIN:VEVENT\nUID:{uid}\nSUMMARY:Match // F11 Example Club\n\
                 DTSTART:20980910T100000\nEND:VEVENT\n"
            )
        })
        .collect();
    format!("BEGIN:VCALENDAR\n{events}END:VCALENDAR\n").into_bytes()
}

/// The app with the season HT-98, whose calendar is at `url`, and a user who
/// has the tile `games-sync` and nothing else.
async fn app_with_season(url: &str) -> (TestApp, Caller) {
    let app = TestApp::new(crate::module()).await;
    app.admin().await;
    let add = ["seasons", "add", "--half", "autumn", "--year", "2098"];
    app.command(ADMIN, &add).await.unwrap();
    let source = [
        "seasons",
        "set-source",
        "HT-98",
        "--url",
        url,
        "--team-suffix",
        "Example Club",
    ];
    app.command(ADMIN, &source).await.unwrap();
    let user = app.user(USER).await;
    app.grant_to_user("games-sync", USER).await;
    (app, user)
}

/// The id of the season with that name, as the sync page gets it.
async fn season_id(app: &TestApp, caller: &Caller, name: &str) -> i64 {
    let answer = app.get(caller, "/sync/seasons").await;
    let seasons = answer.body["seasons"].as_array().expect("seasons").clone();
    let season = seasons.iter().find(|season| season["name"] == name);
    season.expect("the season")["id"].as_i64().expect("an id")
}

/// Presses Sync now: the status and the body.
async fn sync_now(app: &TestApp, caller: &Caller, id: i64, confirm: bool) -> (u16, Value) {
    let path = format!("/sync/seasons/{id}");
    let answer = app
        .send(caller, "POST", &path, json!({ "confirm": confirm }))
        .await;
    (answer.status, answer.body)
}

/// Result and counts of a run.
fn ended(run: &Value) -> Value {
    json!([run["result"], run["added"], run["updated"], run["cancelled"], run["deleted"]])
}

#[test]
fn a_user_with_games_sync_syncs_a_season_and_is_told_the_counts() {
    run(async {
        let server = Server::start(|_| calendar_answer(&calendar(&["a", "b"]))).await;
        let (app, user) = app_with_season(&format!("{}/feed.ics", server.address)).await;
        let seasons = app.get(&user, "/sync/seasons").await;
        let id = season_id(&app, &user, "HT-98").await;
        let (status, run) = sync_now(&app, &user, id, false).await;
        assert_eq!(
            (&seasons.body["seasons"], status, ended(&run)),
            (
                &json!([{ "id": id, "name": "HT-98", "starts_on": "2098-07-01",
                          "ends_on": "2098-12-31", "source_set": true }]),
                200,
                json!(["ok", 2, 0, 0, 0])
            )
        );
    });
}
