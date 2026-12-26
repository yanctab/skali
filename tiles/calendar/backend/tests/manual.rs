//! Events added by hand: through the real router and the commands.

mod common;

use common::{app, Feed, ADMIN, URL};
use skali_module_api::serde_json::{self, Value};
use skali_module_api::sqlx;
use skali_testing::{json, run, Caller, TestApp};

/// A plain event as the form sends it.
fn practice() -> Value {
    json!({
        "kind": "practice",
        "title": "Extra practice",
        "starts_at": "2098-09-01T18:00",
        "ends_at": "2098-09-01T19:30",
        "team": "P12",
        "venue": "North Hall",
        "description": "Bring a ball",
    })
}

/// The audit entries of events: action, target and the whole entry.
async fn audited(app: &TestApp) -> Vec<(String, String, String)> {
    sqlx::query_as(
        "SELECT action, concat(target_kind, ' ', target_id), to_json(a)::text
         FROM skali.audit_log a WHERE action LIKE 'calendar.event.%' ORDER BY id",
    )
    .fetch_all(app.db())
    .await
    .unwrap()
}

#[test]
fn adding_editing_and_deleting_need_calendar_edit_and_are_audited() {
    run(async {
        let (app, _) = app().await;
        let member = app.user("member@club.example").await;
        // Reading the calendar does not let one write it
        app.grant_to_user("calendar", "member@club.example").await;
        let refused = app.send(&member, "POST", "/events", practice()).await;
        app.grant_to_user("calendar-edit", "member@club.example")
            .await;
        let added = app.send(&member, "POST", "/events", practice()).await;
        let id = added.body["id"].as_i64().unwrap();
        let path = format!("/events/{id}");
        let mut moved = practice();
        moved["venue"] = "South Hall".into();
        let edited = app.send(&member, "PUT", &path, moved).await;
        let read = app.get(&member, &path).await;
        let deleted = app.send(&member, "DELETE", &path, Value::Null).await;
        let left = app.get(&member, "/events").await;
        let audit = audited(&app).await;
        let entries: Vec<(&str, &str)> = audit
            .iter()
            .map(|(action, target, _)| (action.as_str(), target.as_str()))
            .collect();
        let target = format!("event {id}");
        assert_eq!(
            (
                refused.status,
                added.status,
                (edited.status, read.body["venue"].clone()),
                read.body["description"].clone(),
                deleted.status,
                left.body["events"].clone(),
                entries,
                audit
                    .iter()
                    .any(|(.., entry)| entry.contains("club.example") || entry.contains("Extra")),
            ),
            (
                403,
                201,
                (200, json!("South Hall")),
                json!("Bring a ball"),
                204,
                json!([]),
                vec![
                    ("calendar.event.created", target.as_str()),
                    ("calendar.event.updated", target.as_str()),
                    ("calendar.event.deleted", target.as_str()),
                ],
                false,
            )
        );
    });
}

#[test]
fn a_holder_of_calendar_edit_is_told_so_on_every_calendar_page() {
    run(async {
        let (app, _) = app().await;
        // Everyone reads the three calendars; the panel does not say who may write
        for tile in ["calendar", "team-calendar", "games"] {
            app.grant_to_public(tile).await;
        }
        let by_name = app.user("member@club.example").await;
        app.grant_to_user("calendar-edit", "member@club.example")
            .await;
        let by_group = app.user("office@club.example").await;
        app.join("office@club.example", "office").await;
        app.grant_to_group("calendar-edit", "office").await;
        let reader = app.user("reader@club.example").await;
        let mut told = Vec::new();
        for caller in [&by_name, &by_group, &reader, &app.anonymous()] {
            for path in ["/may-edit", "/team/may-edit", "/games/may-edit"] {
                told.push(app.get(caller, path).await.body["may_edit"].as_bool());
            }
        }
        let written = app.send(&by_group, "POST", "/events", practice()).await;
        let path = format!("/events/{}", written.body["id"]);
        let edited = app.send(&by_group, "PUT", &path, practice()).await;
        let deleted = app.send(&by_group, "DELETE", &path, Value::Null).await;
        // As the routes that write: a tile turned off is nobody's but an admin's
        app.turn_off("calendar-edit").await;
        let admin = app.admin().await;
        for caller in [&by_name, &admin] {
            told.push(app.get(caller, "/may-edit").await.body["may_edit"].as_bool());
        }
        let (yes, no) = (Some(true), Some(false));
        assert_eq!(
            (told, written.status, edited.status, deleted.status),
            (
                [[yes; 6], [no; 6]]
                    .concat()
                    .into_iter()
                    .chain([no, yes])
                    .collect(),
                201,
                200,
                204
            )
        );
    });
}

#[test]
fn the_commands_give_the_same_results_as_the_routes() {
    run(async {
        let (app, admin) = app().await;
        let by_route = app.send(&admin, "POST", "/events", practice()).await.body;
        let added = command(
            &app,
            &[
                "add",
                "--kind",
                "practice",
                "--title",
                "Extra practice",
                "--start",
                "2098-09-01 18:00",
                "--end",
                "2098-09-01 19:30",
                "--team",
                "P12",
                "--venue",
                "North Hall",
                "--description",
                "Bring a ball",
                "--json",
            ],
        )
        .await;
        let added: Value = serde_json::from_str(&added).unwrap();
        let id = added["id"].to_string();
        let edited = command(&app, &["edit", &id, "--venue", "South Hall", "--json"]).await;
        let edited: Value = serde_json::from_str(&edited).unwrap();
        let read = app.get(&admin, &format!("/events/{id}")).await.body;
        command(&app, &["delete", &id]).await;
        let gone = app.command(ADMIN, &["event", "delete", &id]).await;

        let without_id = |mut event: Value| {
            event.as_object_mut().unwrap().remove("id");
            event
        };
        let mut moved = by_route.clone();
        moved["venue"] = "South Hall".into();
        assert_eq!(
            (
                without_id(added),
                without_id(edited.clone()),
                edited,
                gone,
                audited(&app).await.len(),
            ),
            (
                without_id(by_route),
                without_id(moved),
                read,
                Err("no event has that id".to_string()),
                4,
            )
        );
    });
}

async fn command(app: &TestApp, args: &[&str]) -> String {
    let args: Vec<&str> = std::iter::once("event")
        .chain(args.iter().copied())
        .collect();
    app.command(ADMIN, &args).await.unwrap()
}

/// Adds a source and syncs a match of F11 from it.
async fn imported(app: &TestApp, admin: &Caller) -> Value {
    app.command(ADMIN, &["source", "add", "club", "--url", URL])
        .await
        .unwrap();
    let feed = Feed::with(&["a"]);
    app.command(ADMIN, &["sync", "club", "--file", feed.path()])
        .await
        .unwrap();
    app.get(admin, "/events").await.body["events"][0].clone()
}

#[test]
fn an_imported_event_cannot_be_edited_or_deleted() {
    run(async {
        let (app, admin) = app().await;
        let event = imported(&app, &admin).await;
        let id = event["id"].to_string();
        let path = format!("/events/{id}");
        let edited = app.send(&admin, "PUT", &path, practice()).await;
        let deleted = app.send(&admin, "DELETE", &path, Value::Null).await;
        // Nor is it read alone: that would give its description, which no list does
        let read = app.get(&admin, &path).await;
        let by_command = app
            .command(ADMIN, &["event", "edit", &id, "--venue", "South Hall"])
            .await;
        let left = app.get(&admin, "/events").await.body["events"].clone();
        let reason = json!({ "reason": "event_imported" });
        assert_eq!(
            (
                (edited.status, edited.body),
                (deleted.status, deleted.body),
                (read.status, read.body),
                by_command.is_err(),
                left,
                audited(&app).await.len(),
            ),
            (
                (409, reason.clone()),
                (409, reason.clone()),
                (409, reason),
                true,
                json!([event]),
                0
            )
        );
    });
}

#[test]
fn a_manual_event_keeps_who_added_it_and_no_sync_changes_or_deletes_it() {
    run(async {
        let (app, admin) = app().await;
        imported(&app, &admin).await;
        let added = app.send(&admin, "POST", "/events", practice()).await.body;
        // A feed without the imported event, so that the sync deletes
        let feed = Feed::of("");
        app.command(ADMIN, &["sync", "club", "--file", feed.path(), "--confirm"])
            .await
            .unwrap();
        let path = format!("/events/{}", added["id"]);
        let after = app.get(&admin, &path).await.body;
        let left = app.get(&admin, "/events").await.body["events"].clone();
        // No answer tells who added an event, so the table is asked
        let by: Vec<(Option<String>,)> = sqlx::query_as(
            "SELECT u.email FROM calendar.event e LEFT JOIN skali.users u ON u.id = e.created_by",
        )
        .fetch_all(app.db())
        .await
        .unwrap();
        assert_eq!(
            (after, left.as_array().unwrap().len(), by),
            (added, 1, vec![(Some(ADMIN.to_string()),)])
        );
    });
}

#[test]
fn a_game_takes_home_away_series_and_gathering_and_a_team_is_optional() {
    run(async {
        let (app, admin) = app().await;
        let added = command(
            &app,
            &[
                "add",
                "--kind",
                "match",
                "--title",
                "Friendly",
                "--start",
                "2098-09-05 13:00",
                "--end",
                "2098-09-05 14:30",
                "--team",
                "New Team",
                "--home",
                "Example Club",
                "--away",
                "North IF",
                "--series",
                "Friendlies",
                "--gathering",
                "2098-09-05 12:15",
                "--json",
            ],
        )
        .await;
        let added: Value = serde_json::from_str(&added).unwrap();
        let path = format!("/events/{}", added["id"]);
        command(&app, &["edit", &added["id"].to_string(), "--venue", "Hall"]).await;
        let game = app.get(&admin, &path).await.body;
        // A plain event has none of a game's fields, and needs no team
        let mut plain = practice();
        plain["team"] = "".into();
        plain["home"] = "Example Club".into();
        plain["gathers_at"] = "2098-09-01T17:00".into();
        let plain = app.send(&admin, "POST", "/events", plain).await.body;
        let mut refused = Vec::new();
        for (field, value) in [("title", " "), ("ends_at", "2098-09-01T17:00")] {
            let mut event = practice();
            event[field] = value.into();
            let answer = app.send(&admin, "POST", "/events", event).await;
            refused.push((answer.status, answer.body["reason"].clone()));
        }
        let of_a_game = |event: &Value| {
            ["team", "home", "away", "series", "gathers_at"].map(|field| event[field].clone())
        };
        assert_eq!(
            (of_a_game(&game), of_a_game(&plain), refused),
            (
                [
                    json!("New Team"),
                    json!("Example Club"),
                    json!("North IF"),
                    json!("Friendlies"),
                    json!("2098-09-05T12:15:00+02:00"),
                ],
                [
                    json!(""),
                    Value::Null,
                    Value::Null,
                    Value::Null,
                    plain["starts_at"].clone(),
                ],
                vec![
                    (400, json!("title_empty")),
                    (400, json!("end_before_start"))
                ],
            )
        );
    });
}

/// A match between two teams, without a title.
fn untitled() -> Value {
    json!({
        "kind": "match",
        "title": " ",
        "starts_at": "2098-09-05T13:00",
        "ends_at": "2098-09-05T14:30",
        "home": "Example Club",
        "away": "North IF",
    })
}

#[test]
fn a_game_without_a_title_is_called_by_its_teams_everywhere() {
    run(async {
        let (app, admin) = app().await;
        let added = app.send(&admin, "POST", "/events", untitled()).await;
        let mut cup = untitled();
        cup["kind"] = "cup".into();
        cup.as_object_mut().unwrap().remove("title");
        let cup = app.send(&admin, "POST", "/events", cup).await;
        let path = format!("/events/{}", added.body["id"]);
        let read = app.get(&admin, &path).await.body;
        app.mcp_settings(true, true).await;
        app.grant_to_public("calendar").await;
        let mut titles = Vec::new();
        for path in ["/events", "/games"] {
            let list = app.get(&admin, path).await.body;
            titles.push(list[&path[1..]][0]["title"].clone());
        }
        let params = json!({ "name": "list_events", "arguments": {} });
        let told = app.mcp("tools/call", params).await.body;
        let told = told["result"]["content"][0]["text"].as_str().unwrap();
        let told: Value = serde_json::from_str(told).unwrap();
        titles.push(told[0]["title"].clone());
        titles.push(added.body["title"].clone());

        let name = json!("Example Club – North IF");
        assert_eq!(
            (added.status, cup.status, titles, &read["own_title"]),
            (201, 201, vec![name; 4], &json!(""))
        );
    });
}

#[test]
fn the_name_of_a_game_without_a_title_follows_its_teams() {
    run(async {
        let (app, _) = app().await;
        let add = [
            "add",
            "--kind",
            "match",
            "--start",
            "2098-09-05 13:00",
            "--end",
            "2098-09-05 14:30",
            "--home",
            "Example Club",
            "--away",
            "North IF",
            "--json",
        ];
        let added: Value = serde_json::from_str(&command(&app, &add).await).unwrap();
        let id = added["id"].to_string();
        let edit = ["edit", &id, "--away", "South BK", "--json"];
        let edited: Value = serde_json::from_str(&command(&app, &edit).await).unwrap();
        assert_eq!(
            (&added["title"], &edited["title"]),
            (
                &json!("Example Club – North IF"),
                &json!("Example Club – South BK")
            )
        );
    });
}

#[test]
fn another_kind_and_a_game_that_lacks_a_team_still_need_a_title() {
    run(async {
        let (app, admin) = app().await;
        let mut refused = Vec::new();
        for (field, value) in [("kind", "practice"), ("home", " "), ("away", "")] {
            let mut event = untitled();
            event[field] = value.into();
            let answer = app.send(&admin, "POST", "/events", event).await;
            refused.push((answer.status, answer.body["reason"].clone()));
        }
        let add = [
            "event",
            "add",
            "--kind",
            "cup",
            "--start",
            "2098-09-05 13:00",
            "--end",
            "2098-09-05 14:30",
            "--home",
            "Example Club",
        ];
        let by_command = app.command(ADMIN, &add).await;
        let why = "the event needs a title; only a match or a cup with both --home and --away \
                   can do without one";
        assert_eq!(
            (refused, by_command),
            (vec![(400, json!("title_empty")); 3], Err(why.to_string()))
        );
    });
}
