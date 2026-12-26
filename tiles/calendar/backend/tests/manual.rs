//! Events added by hand: through the real router and the commands.

mod common;

use common::app;
use skali_module_api::serde_json::Value;
use skali_module_api::sqlx;
use skali_testing::{json, run, TestApp};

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
