//! Each team of the calendar has a colour of the kit's sixteen, its own until
//! an admin changes it.

mod common;

use common::{app, Feed, ADMIN, URL};
use skali_module_api::serde_json::Value;
use skali_testing::{json, run, Caller, TestApp};

/// Adds a match of this team by hand, as an admin would.
async fn game_of(app: &TestApp, admin: &Caller, team: &str) {
    let event = json!({
        "kind": "match", "team": team, "title": "A game",
        "starts_at": "2098-08-10T10:00", "ends_at": "2098-08-10T11:00"
    });
    let added = app.send(admin, "POST", "/events", event).await;
    assert_eq!(added.status, 201, "{}", added.body);
}

/// The colour of each team, as the calendar's pages read them.
async fn colours(app: &TestApp, admin: &Caller) -> Value {
    app.get(admin, "/teams").await.body["colours"].clone()
}

/// Syncs a feed with a match of each of these teams.
async fn synced(app: &TestApp, teams: &[&str]) {
    let events: String = teams
        .iter()
        .map(|team| {
            format!(
                "BEGIN:VEVENT\nUID:{team}\nSUMMARY:Match // {team}\n\
                 DTSTART:20980810T100000\nEND:VEVENT\n"
            )
        })
        .collect();
    let feed = Feed::of(&events);
    app.command(ADMIN, &["sync", "club", "--file", feed.path(), "--confirm"])
        .await
        .unwrap();
}

async fn with_source() -> (TestApp, Caller) {
    let (app, admin) = app().await;
    app.command(ADMIN, &["source", "add", "club", "--url", URL])
        .await
        .unwrap();
    (app, admin)
}

#[test]
fn a_new_team_gets_the_next_unused_colour_and_keeps_it_across_syncs() {
    run(async {
        let (app, admin) = with_source().await;
        synced(&app, &["P12"]).await;
        synced(&app, &["F11"]).await;
        // Gone from the feed and back again: it is the same team
        synced(&app, &["F11", "P12", "P9"]).await;
        assert_eq!(
            colours(&app, &admin).await,
            json!({ "P12": 1, "F11": 2, "P9": 3 })
        );
    });
}

#[test]
fn a_team_of_an_event_added_by_hand_gets_a_colour() {
    run(async {
        let (app, admin) = app().await;
        game_of(&app, &admin, "P12").await;
        game_of(&app, &admin, "F11").await;
        assert_eq!(colours(&app, &admin).await, json!({ "P12": 1, "F11": 2 }));
    });
}

#[test]
fn after_the_sixteen_colours_the_least_used_is_given() {
    run(async {
        let (app, admin) = app().await;
        for team in 1..=17 {
            game_of(&app, &admin, &format!("T{team:02}")).await;
        }
        assert_eq!(colours(&app, &admin).await["T17"], 1);
    });
}

async fn recolour(app: &TestApp, admin: &Caller, team: &str, colour: i16) -> (u16, Value) {
    let body = json!({ "team": team, "colour": colour });
    let answer = app.send(admin, "PUT", "/admin/teams/colour", body).await;
    (answer.status, answer.body)
}

#[test]
fn an_admin_changes_the_colour_of_a_team() {
    run(async {
        let (app, admin) = app().await;
        game_of(&app, &admin, "P12").await;
        let changed = recolour(&app, &admin, "P12", 7).await;
        let tab = app.get(&admin, "/admin/teams").await.body;
        assert_eq!(
            (
                changed.0,
                colours(&app, &admin).await,
                tab["teams"][0]["colour"].clone()
            ),
            (204, json!({ "P12": 7 }), json!(7))
        );
    });
}

#[test]
fn a_colour_outside_the_set_or_of_an_unknown_team_is_refused() {
    run(async {
        let (app, admin) = app().await;
        game_of(&app, &admin, "P12").await;
        assert_eq!(
            [
                recolour(&app, &admin, "P12", 17).await,
                recolour(&app, &admin, "P12", 0).await,
                recolour(&app, &admin, "F11", 3).await,
            ],
            [
                (400, json!({ "reason": "colour_invalid" })),
                (400, json!({ "reason": "colour_invalid" })),
                (404, json!({ "reason": "calendar_team_unknown" })),
            ]
        );
    });
}
