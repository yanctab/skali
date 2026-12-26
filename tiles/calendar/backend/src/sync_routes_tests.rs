//! `POST /sync/sources/{id}`, fetched from a calendar server of the tests.

use skali_testing::{json, run, TestApp};

use crate::fetch::tests::{calendar_answer, Server};

const USER: &str = "office@club.example";

/// A calendar with a match in August 2098 for each uid.
fn calendar(uids: &[&str]) -> Vec<u8> {
    let events: String = uids
        .iter()
        .map(|uid| {
            format!(
                "BEGIN:VEVENT\nUID:{uid}\nSUMMARY:Match // F11\nDTSTART:20980810T100000\n\
                 END:VEVENT\n"
            )
        })
        .collect();
    format!("BEGIN:VCALENDAR\n{events}END:VCALENDAR\n").into_bytes()
}

#[test]
fn sync_now_fetches_and_syncs_one_source_and_confirm_runs_a_stopped_sync_through() {
    run(async {
        // The first fetch has three events, the later ones one
        let fetches = std::sync::atomic::AtomicUsize::new(0);
        let server = Server::start(move |_| {
            let first = fetches.fetch_add(1, std::sync::atomic::Ordering::SeqCst) == 0;
            let uids: &[&str] = if first { &["a", "b", "c"] } else { &["a"] };
            calendar_answer(&calendar(uids))
        })
        .await;
        let app = TestApp::new(crate::module()).await;
        let admin = app.admin().await;
        for name in ["club", "other"] {
            let source = json!({ "name": name, "kind": "svenskalag", "url": server.address });
            app.send(&admin, "POST", "/admin/sources", source).await;
        }
        let user = app.user(USER).await;
        app.grant_to_user("calendar-sync", USER).await;
        let mut runs = Vec::new();
        for confirm in [false, false, true] {
            let body = json!({ "confirm": confirm });
            let answer = app.send(&user, "POST", "/sync/sources/1", body).await;
            let run = answer.body;
            runs.push((
                answer.status,
                run["trigger"].clone(),
                run["result"].clone(),
                run["deleted"].clone(),
            ));
        }
        let logged = |id: i64| {
            let app = &app;
            let user = &user;
            async move {
                let status = app.get(user, &format!("/sync/sources/{id}")).await;
                status.body["runs"].as_array().unwrap().len()
            }
        };
        let unknown = app
            .send(
                &user,
                "POST",
                "/sync/sources/9",
                json!({ "confirm": false }),
            )
            .await;
        assert_eq!(
            (runs, logged(1).await, logged(2).await, unknown.status),
            (
                vec![
                    (200, json!("manual"), json!("ok"), json!(0)),
                    (200, json!("manual"), json!("stopped"), json!(2)),
                    (200, json!("manual"), json!("ok"), json!(2)),
                ],
                3,
                0,
                404
            )
        );
    });
}
