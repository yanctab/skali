//! Events whose title may name a game: the tag, and the mark that answers it.

mod common;

use common::{app, Feed, ADMIN, URL};
use skali_module_api::serde_json::{json, Value};
use skali_module_api::sqlx;
use skali_testing::{run, Caller, TestApp};

/// A calendar with an event for each uid and title.
fn feed(events: &[(&str, &str)]) -> Feed {
    let events: String = events
        .iter()
        .map(|(uid, title)| {
            format!(
                "BEGIN:VEVENT\nUID:{uid}\nSUMMARY:{title}\nDTSTART:20980810T100000\n\
                 LOCATION:Sport Hall\nEND:VEVENT\n"
            )
        })
        .collect();
    Feed::of(&events)
}

/// Syncs these events into the source `club`.
async fn sync(app: &TestApp, events: &[(&str, &str)]) {
    let feed = feed(events);
    app.command(ADMIN, &["sync", "club", "--file", feed.path(), "--confirm"])
        .await
        .unwrap();
}

/// The calendar with these events synced from one source.
async fn synced(events: &[(&str, &str)]) -> (TestApp, Caller) {
    let (app, admin) = app().await;
    app.command(ADMIN, &["source", "add", "club", "--url", URL])
        .await
        .unwrap();
    sync(&app, events).await;
    (app, admin)
}

/// The events of a list, each with what these fields hold, by title.
async fn listed(app: &TestApp, caller: &Caller, path: &str, fields: &[&str]) -> Vec<Value> {
    let answer = app.get(caller, path).await.body;
    let name = if path.starts_with("/games") {
        "games"
    } else {
        "events"
    };
    let mut events = answer[name].as_array().unwrap().clone();
    events.sort_by_key(|event| event["title"].to_string());
    events
        .iter()
        .map(|event| fields.iter().map(|field| event[*field].clone()).collect())
        .collect()
}

const TAGGED: [&str; 5] = ["title", "kind", "maybe_game", "home", "away"];

#[test]
fn a_title_with_two_sides_is_an_event_tagged_may_be_a_game_with_its_sides() {
    run(async {
        let (app, admin) = synced(&[
            ("a", "Example P13 - North IF"),
            ("b", "North IF - Example P13 // P13"),
        ])
        .await;

        assert_eq!(
            listed(&app, &admin, "/events", &TAGGED).await,
            [
                json!([
                    "Example P13 - North IF",
                    "event",
                    true,
                    "Example P13",
                    "North IF"
                ]),
                json!([
                    "North IF - Example P13",
                    "event",
                    true,
                    "North IF",
                    "Example P13"
                ]),
            ]
        );
    });
}

#[test]
fn a_clear_title_is_read_without_a_tag() {
    run(async {
        let (app, admin) = synced(&[
            ("a", "Cup: A - B"),
            ("b", "Match: A - B (Series)"),
            ("c", "Träning - A"),
            ("d", "Årsmöte"),
            ("e", "Halvtid -"),
            ("f", "P12-P13"),
        ])
        .await;
        let add = [
            "source",
            "edit",
            "club",
            "--cup-word",
            "Cup",
            "--practice-word",
            "träning",
        ];
        app.command(ADMIN, &add).await.unwrap();
        sync(
            &app,
            &[
                ("a", "Cup: A - B"),
                ("b", "Match: A - B (Series)"),
                ("c", "Träning - A"),
                ("d", "Årsmöte"),
                ("e", "Halvtid -"),
                ("f", "P12-P13"),
            ],
        )
        .await;

        assert_eq!(
            listed(&app, &admin, "/events", &TAGGED).await,
            [
                json!(["Cup: A - B", "cup", null, null, null]),
                json!(["Halvtid -", "event", null, null, null]),
                json!(["Match: A - B (Series)", "match", null, "A", "B"]),
                json!(["P12-P13", "event", null, null, null]),
                json!(["Träning - A", "practice", null, null, null]),
                json!(["Årsmöte", "event", null, null, null]),
            ]
        );
    });
}

/// The id of the one event of the calendar.
async fn only_id(app: &TestApp, caller: &Caller) -> i64 {
    let answer = app.get(caller, "/events").await.body;
    answer["events"][0]["id"].as_i64().unwrap()
}

/// Marks the event as a game or not.
async fn mark(app: &TestApp, caller: &Caller, id: i64, game: bool) -> (u16, Value) {
    let path = format!("/events/{id}/game");
    let answer = app
        .send(caller, "PUT", &path, json!({ "game": game }))
        .await;
    (answer.status, answer.body)
}

/// How many home games next weekend's post has.
async fn home_games(app: &TestApp, caller: &Caller) -> usize {
    let post = app.get(caller, "/weekend-post").await.body;
    let days = post["days"].as_array().unwrap();
    days.iter()
        .map(|day| day["rows"].as_array().unwrap().len())
        .sum()
}

#[test]
fn a_tagged_event_is_a_game_and_a_home_game_of_the_post_only_once_marked_one() {
    run(async {
        let (app, admin) = app().await;
        let weekend = app.get(&admin, "/weekend-post/weekend").await.body;
        let saturday = weekend["saturday"].as_str().unwrap().replace('-', "");
        app.command(ADMIN, &["source", "add", "club", "--url", URL])
            .await
            .unwrap();
        let events = Feed::of(&format!(
            "BEGIN:VEVENT\nUID:a\nSUMMARY:Example P13 - North IF // P13\n\
             DTSTART;TZID=Europe/Stockholm:{saturday}T100000\nLOCATION:Sport Hall\nEND:VEVENT\n"
        ));
        app.command(ADMIN, &["sync", "club", "--file", events.path()])
            .await
            .unwrap();
        let venues = json!({ "home_venues": ["sport hall"] });
        app.send(&admin, "PUT", "/admin/weekend-post/settings", venues)
            .await;
        let fields = ["kind", "maybe_game", "home", "away", "series"];
        let before = (
            listed(&app, &admin, "/games", &fields).await,
            home_games(&app, &admin).await,
        );

        let id = only_id(&app, &admin).await;
        let (status, answered) = mark(&app, &admin, id, true).await;

        let cup = json!(["cup", null, "Example P13", "North IF", null]);
        assert_eq!(
            (
                before,
                (status, answered["kind"].clone()),
                listed(&app, &admin, "/games", &fields).await,
                home_games(&app, &admin).await,
            ),
            ((vec![], 0), (200, json!("cup")), vec![cup], 1)
        );
    });
}

#[test]
fn marked_as_not_a_game_the_tag_goes_and_it_stays_an_event() {
    run(async {
        let (app, admin) = synced(&[("a", "Example - Annual meeting")]).await;
        let id = only_id(&app, &admin).await;

        let (status, _) = mark(&app, &admin, id, false).await;

        assert_eq!(
            (status, listed(&app, &admin, "/events", &TAGGED).await),
            (
                200,
                vec![json!([
                    "Example - Annual meeting",
                    "event",
                    null,
                    null,
                    null
                ])]
            )
        );
    });
}

#[test]
fn only_a_holder_of_calendar_edit_marks_and_only_a_tagged_event() {
    run(async {
        let (app, admin) = synced(&[("a", "Example P13 - North IF")]).await;
        let member = app.user("member@club.example").await;
        app.grant_to_user("calendar", "member@club.example").await;
        let id = only_id(&app, &admin).await;

        let refused = mark(&app, &member, id, true).await.0;
        app.grant_to_user("calendar-edit", "member@club.example")
            .await;
        let allowed = mark(&app, &member, id, true).await.0;
        let again = mark(&app, &member, id, false).await;
        let unknown = mark(&app, &member, id + 1, true).await;

        assert_eq!(
            (refused, allowed, again, unknown),
            (
                403,
                200,
                (409, json!({ "reason": "not_tagged" })),
                (404, json!({ "reason": "event_unknown" }))
            )
        );
    });
}

#[test]
fn a_sync_keeps_the_mark_while_the_title_is_the_same() {
    run(async {
        let games = [("a", "Example P13 - North IF"), ("b", "Example - Meeting")];
        let (app, admin) = synced(&games).await;
        let ids = app.get(&admin, "/events").await.body["events"].clone();
        for event in ids.as_array().unwrap() {
            let game = event["title"] == "Example P13 - North IF";
            mark(&app, &admin, event["id"].as_i64().unwrap(), game).await;
        }
        let marked = listed(&app, &admin, "/events", &TAGGED).await;

        sync(&app, &games).await;
        let kept = listed(&app, &admin, "/events", &TAGGED).await;
        sync(&app, &[("a", "Example P13 - South BK"), ("b", "Meeting")]).await;

        assert_eq!(
            (kept, listed(&app, &admin, "/events", &TAGGED).await),
            (
                marked,
                vec![
                    json!([
                        "Example P13 - South BK",
                        "event",
                        true,
                        "Example P13",
                        "South BK"
                    ]),
                    json!(["Meeting", "event", null, null, null]),
                ]
            )
        );
    });
}

#[test]
fn a_sync_tags_the_events_already_stored_without_making_new_ones() {
    run(async {
        let events = [("a", "Example P13 - North IF")];
        let (app, admin) = synced(&events).await;
        let id = only_id(&app, &admin).await;
        // As a sync stored it before there was a tag
        sqlx::query("UPDATE calendar.event SET game_mark = NULL, home = NULL, away = NULL")
            .execute(app.db())
            .await
            .unwrap();

        sync(&app, &events).await;

        assert_eq!(
            listed(&app, &admin, "/events", &["id", "maybe_game", "home"]).await,
            [json!([id, true, "Example P13"])]
        );
    });
}

#[test]
fn a_listed_event_says_that_it_is_marked_only_once_it_is() {
    run(async {
        let games = [("a", "Example P13 - North IF"), ("b", "Example - Meeting")];
        let (app, admin) = synced(&games).await;
        let events = app.get(&admin, "/events").await.body["events"].clone();
        let before = listed(&app, &admin, "/events", &["marked"]).await;

        for event in events.as_array().unwrap() {
            let game = event["title"] == "Example P13 - North IF";
            mark(&app, &admin, event["id"].as_i64().unwrap(), game).await;
        }

        assert_eq!(
            (before, listed(&app, &admin, "/events", &["marked"]).await),
            (
                vec![json!([null]), json!([null])],
                vec![json!([true]), json!([true])]
            )
        );
    });
}

/// Takes back the mark of the event.
async fn take_back(app: &TestApp, caller: &Caller, id: i64) -> (u16, Value) {
    let path = format!("/events/{id}/unmark");
    let answer = app.send(caller, "POST", &path, json!({})).await;
    (answer.status, answer.body)
}

#[test]
fn a_game_mark_taken_back_leaves_a_tagged_event_out_of_the_games_and_the_post() {
    run(async {
        let (app, admin) = app().await;
        let weekend = app.get(&admin, "/weekend-post/weekend").await.body;
        let saturday = weekend["saturday"].as_str().unwrap().replace('-', "");
        app.command(ADMIN, &["source", "add", "club", "--url", URL])
            .await
            .unwrap();
        let events = Feed::of(&format!(
            "BEGIN:VEVENT\nUID:a\nSUMMARY:Example P13 - North IF // P13\n\
             DTSTART;TZID=Europe/Stockholm:{saturday}T100000\nLOCATION:Sport Hall\nEND:VEVENT\n"
        ));
        app.command(ADMIN, &["sync", "club", "--file", events.path()])
            .await
            .unwrap();
        let venues = json!({ "home_venues": ["sport hall"] });
        app.send(&admin, "PUT", "/admin/weekend-post/settings", venues)
            .await;
        let id = only_id(&app, &admin).await;
        mark(&app, &admin, id, true).await;

        let (status, answered) = take_back(&app, &admin, id).await;

        let tagged = json!([
            "Example P13 - North IF",
            "event",
            true,
            "Example P13",
            "North IF"
        ]);
        assert_eq!(
            (
                (status, answered["maybe_game"].clone()),
                listed(&app, &admin, "/events", &TAGGED).await,
                listed(&app, &admin, "/games", &TAGGED).await,
                home_games(&app, &admin).await,
            ),
            ((200, json!(true)), vec![tagged], vec![], 0)
        );
    });
}

#[test]
fn a_not_a_game_mark_taken_back_brings_the_tag_and_its_sides_back() {
    run(async {
        let (app, admin) = synced(&[("a", "Example - Annual meeting")]).await;
        let id = only_id(&app, &admin).await;
        mark(&app, &admin, id, false).await;

        let (status, _) = take_back(&app, &admin, id).await;

        assert_eq!(
            (status, listed(&app, &admin, "/events", &TAGGED).await),
            (
                200,
                vec![json!([
                    "Example - Annual meeting",
                    "event",
                    true,
                    "Example",
                    "Annual meeting"
                ])]
            )
        );
    });
}

#[test]
fn an_event_whose_mark_was_taken_back_can_be_marked_again() {
    run(async {
        let (app, admin) = synced(&[("a", "Example P13 - North IF")]).await;
        let id = only_id(&app, &admin).await;
        mark(&app, &admin, id, false).await;
        take_back(&app, &admin, id).await;

        let (status, answered) = mark(&app, &admin, id, true).await;

        assert_eq!(
            (status, answered["kind"].clone(), answered["home"].clone()),
            (200, json!("cup"), json!("Example P13"))
        );
    });
}

#[test]
fn the_next_sync_keeps_an_event_whose_mark_was_taken_back_tagged_and_unmarked() {
    run(async {
        let events = [("a", "Example P13 - North IF")];
        let (app, admin) = synced(&events).await;
        let id = only_id(&app, &admin).await;
        mark(&app, &admin, id, true).await;
        take_back(&app, &admin, id).await;

        sync(&app, &events).await;

        let fields = ["id", "kind", "maybe_game", "marked"];
        assert_eq!(
            listed(&app, &admin, "/events", &fields).await,
            [json!([id, "event", true, null])]
        );
    });
}

#[test]
fn only_a_holder_of_calendar_edit_takes_a_mark_back_and_only_of_a_marked_event() {
    run(async {
        let (app, admin) = synced(&[("a", "Example P13 - North IF")]).await;
        let member = app.user("member@club.example").await;
        app.grant_to_user("calendar", "member@club.example").await;
        let id = only_id(&app, &admin).await;
        mark(&app, &admin, id, true).await;

        let refused = take_back(&app, &member, id).await.0;
        app.grant_to_user("calendar-edit", "member@club.example")
            .await;
        let allowed = take_back(&app, &member, id).await.0;
        let again = take_back(&app, &member, id).await;
        let unknown = take_back(&app, &member, id + 1).await;
        let audited: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM skali.audit_log WHERE action = 'calendar.event.unmarked'",
        )
        .fetch_one(app.db())
        .await
        .unwrap();

        assert_eq!(
            (refused, allowed, again, unknown, audited),
            (
                403,
                200,
                (409, json!({ "reason": "not_marked" })),
                (404, json!({ "reason": "event_unknown" })),
                1
            )
        );
    });
}
