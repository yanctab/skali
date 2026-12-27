//! `skali calendar ...`.

mod common;

use common::{app, Feed, ADMIN, URL};
use skali_module_api::serde_json::{self, Value};
use skali_module_api::sqlx;
use skali_testing::{record_logs, run, TestApp};

async fn command(app: &TestApp, args: &[&str]) -> String {
    app.command(ADMIN, args).await.unwrap()
}

async fn listed(app: &TestApp) -> Vec<Value> {
    let listed = command(app, &["source", "list", "--json"]).await;
    let mut listed: Value = serde_json::from_str(&listed).unwrap();
    listed["sources"].as_array_mut().unwrap().clone()
}

#[test]
fn sources_are_added_listed_changed_and_removed() {
    run(async {
        let (app, _) = app().await;
        let add = ["source", "add", "club", "--url", URL, "--cup-word", "Cup"];
        command(&app, &add).await;
        let edit = [
            "source",
            "edit",
            "club",
            "--name",
            "main",
            "--team-suffix",
            "Example Club",
            "--practice-word",
            "practice",
            "--sync-daily",
            "false",
        ];
        command(&app, &edit).await;
        let sources = listed(&app).await;
        let shown = |field: &str| sources[0][field].clone();
        assert_eq!(
            [
                shown("name"),
                shown("team_suffix"),
                shown("cup_words"),
                shown("practice_words"),
                shown("sync_daily"),
                shown("url"),
            ],
            [
                Value::from("main"),
                Value::from("Example Club"),
                Value::from(vec!["Cup"]),
                Value::from(vec!["practice"]),
                Value::from(false),
                Value::Null,
            ]
        );
        let kept = app.command(ADMIN, &["source", "remove", "main"]).await;
        assert!(kept.is_err());
        assert_eq!(listed(&app).await.len(), 1);
        command(&app, &["source", "remove", "main", "--yes"]).await;
        assert!(listed(&app).await.is_empty());
    });
}

#[test]
fn a_dry_run_writes_nothing_and_a_sync_from_a_file_is_logged() {
    run(async {
        let (app, admin) = app().await;
        command(&app, &["source", "add", "club", "--url", URL]).await;
        let feed = Feed::with(&["a", "b", "c"]);
        let dry = command(
            &app,
            &["sync", "club", "--file", feed.path(), "--dry-run", "--json"],
        )
        .await;
        let after_dry = app.get(&admin, "/sync/sources/1").await.body;
        command(&app, &["sync", "club", "--file", feed.path()]).await;
        let less = Feed::with(&["a"]);
        let stopped = app
            .command(ADMIN, &["sync", "club", "--file", less.path()])
            .await;
        let confirmed = command(
            &app,
            &["sync", "club", "--file", less.path(), "--confirm", "--json"],
        )
        .await;
        let dry: Value = serde_json::from_str(&dry).unwrap();
        let confirmed: Value = serde_json::from_str(&confirmed).unwrap();
        let runs = app.get(&admin, "/sync/sources/1").await.body["runs"].clone();
        let results: Vec<&str> = runs
            .as_array()
            .unwrap()
            .iter()
            .map(|run| run["result"].as_str().unwrap())
            .collect();
        assert_eq!(
            (
                dry["added"].as_array().unwrap().len(),
                dry.to_string().contains("Kim Example"),
                after_dry["runs"].as_array().unwrap().len(),
                stopped.is_err(),
                confirmed["deleted"].as_i64(),
                results,
            ),
            (3, false, 0, true, Some(2), vec!["ok", "stopped", "ok"])
        );
    });
}

#[test]
fn the_calendar_address_is_in_no_output_error_log_or_audit_entry() {
    let logs = record_logs();
    run(async {
        let (app, _) = app().await;
        let mut said = vec![
            command(&app, &["source", "add", "club", "--url", URL, "--json"]).await,
            command(&app, &["source", "edit", "club", "--url", URL]).await,
            command(&app, &["source", "list"]).await,
            command(&app, &["source", "list", "--json"]).await,
        ];
        for args in [
            &["source", "add", "club", "--url", URL][..],
            &[
                "source",
                "add",
                "other",
                "--url",
                "http://club.example/private-key",
            ],
            &["source", "add", "other", "--url", URL, "more-private-key"],
            &["source", "edit", "club", "--url", "private-key"],
            &["sync", "club"],
            &["sync", "club", "--file", "/no/private-key"],
            &["sync", "club", URL],
        ] {
            said.push(app.command(ADMIN, args).await.unwrap_err());
        }
        let audited: Vec<String> =
            sqlx::query_scalar("SELECT to_json(a)::text FROM skali.audit_log a")
                .fetch_all(app.db())
                .await
                .unwrap();
        let actions: Vec<bool> = [
            "calendar.source.created",
            "calendar.source.updated",
            "calendar.source.synced",
        ]
        .iter()
        .map(|action| audited.iter().any(|entry| entry.contains(action)))
        .collect();
        said.extend(audited);
        said.push(logs.text());
        let leaked: Vec<&String> = said
            .iter()
            .filter(|text| text.contains("private-key"))
            .collect();
        assert_eq!((leaked, actions), (Vec::new(), vec![true, true, true]));
    });
}

#[test]
fn a_dry_run_says_why_a_recurring_event_is_skipped() {
    run(async {
        let (app, _) = app().await;
        command(&app, &["source", "add", "club", "--url", URL]).await;
        let feed = Feed::with(&["a\nRRULE:FREQ=WEEKLY"]);
        let said = command(&app, &["sync", "club", "--file", feed.path(), "--dry-run"]).await;
        assert!(
            said.contains("Match // F11: recurrence not understood"),
            "{said}"
        );
    });
}

/// A calendar with a match, and one on the day after it without a start.
fn with_an_unreadable_event() -> Feed {
    Feed::of(
        "BEGIN:VEVENT\nUID:a\nSUMMARY:Match // F11\nDTSTART:20980810T100000\nEND:VEVENT\n\
         BEGIN:VEVENT\nUID:b\nSUMMARY:Utan tid // F11\nEND:VEVENT\n",
    )
}

const SKIPPED: &str = "\nSkipped:\n  no date  Utan tid // F11: no readable start";

#[test]
fn a_sync_prints_the_events_it_skipped_as_a_dry_run_does() {
    run(async {
        let (app, _) = app().await;
        command(&app, &["source", "add", "club", "--url", URL]).await;
        let feed = with_an_unreadable_event();
        let dry = command(&app, &["sync", "club", "--file", feed.path(), "--dry-run"]).await;
        let synced = command(&app, &["sync", "club", "--file", feed.path()]).await;
        assert_eq!(
            (dry.contains(SKIPPED), synced),
            (
                true,
                format!("club: synced: 1 added, 0 updated, 0 cancelled, 0 deleted.{SKIPPED}")
            )
        );
    });
}

#[test]
fn the_run_log_names_twenty_skipped_events_and_counts_all() {
    run(async {
        let (app, admin) = app().await;
        command(&app, &["source", "add", "club", "--url", URL]).await;
        let events: String = (1..=21)
            .map(|n| format!("BEGIN:VEVENT\nUID:{n}\nSUMMARY:Utan tid {n}\nEND:VEVENT\n"))
            .collect();
        let feed = Feed::of(&events);
        command(&app, &["sync", "club", "--file", feed.path()]).await;
        let logged = app.get(&admin, "/sync/sources/1").await.body["runs"][0].clone();
        let named = logged["skipped"].as_array().map(Vec::len);
        assert_eq!(
            (
                named,
                logged["skipped_count"].as_u64(),
                &logged["skipped"][0]
            ),
            (
                Some(20),
                Some(21),
                &serde_json::json!({"title": "Utan tid 1", "date": null, "reason": "no_start"})
            )
        );
    });
}

#[test]
fn the_audit_entry_of_a_sync_has_how_many_events_were_skipped_and_no_title() {
    run(async {
        let (app, _) = app().await;
        command(&app, &["source", "add", "club", "--url", URL]).await;
        let feed = with_an_unreadable_event();
        command(&app, &["sync", "club", "--file", feed.path()]).await;
        let entry: String = sqlx::query_scalar(
            "SELECT to_json(a)::text FROM skali.audit_log a
             WHERE to_json(a)::text LIKE '%calendar.source.synced%'",
        )
        .fetch_one(app.db())
        .await
        .unwrap();
        let entry = entry.replace(' ', "");
        assert_eq!(
            (entry.contains("\"skipped\":1"), entry.contains("Utan")),
            (true, false),
            "{entry}"
        );
    });
}
