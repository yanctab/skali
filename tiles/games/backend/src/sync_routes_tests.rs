//! Sync now through skali's real router, the calendar coming from the test
//! server.

use std::io;
use std::sync::{mpsc, Arc, Mutex};
use std::time::Duration;

use skali_module_api::serde_json::Value;
use skali_module_api::sqlx;
use skali_testing::{json, run, Answer, Caller, TestApp};

use crate::fetch::tests::{answer, calendar_answer, Server};
use crate::sync::{self, By, SyncError, Trigger};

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
    json!([
        run["result"],
        run["added"],
        run["updated"],
        run["cancelled"],
        run["deleted"]
    ])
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

#[test]
fn a_run_is_answered_with_200_however_it_ended_and_confirming_runs_a_stopped_one_through() {
    run(async {
        let feed = Arc::new(Mutex::new(calendar_answer(&calendar(&["a", "b", "c"]))));
        let served = feed.clone();
        let server = Server::start(move |_| served.lock().unwrap().clone()).await;
        let (app, user) = app_with_season(&server.address).await;
        let id = season_id(&app, &user, "HT-98").await;
        sync_now(&app, &user, id, false).await;
        *feed.lock().unwrap() = calendar_answer(&calendar(&["a"]));
        let (stopped_status, stopped) = sync_now(&app, &user, id, false).await;
        let (confirmed_status, confirmed) = sync_now(&app, &user, id, true).await;
        *feed.lock().unwrap() = calendar_answer(b"<html>Log in</html>");
        let (failed_status, failed) = sync_now(&app, &user, id, false).await;
        assert_eq!(
            (
                (stopped_status, ended(&stopped), &stopped["trigger"]),
                (confirmed_status, ended(&confirmed)),
                (failed_status, ended(&failed), &failed["error"]),
            ),
            (
                (200, json!(["stopped", 0, 0, 0, 2]), &json!("manual")),
                (200, json!(["ok", 0, 0, 0, 2])),
                (
                    200,
                    json!(["failed", 0, 0, 0, 0]),
                    &json!("the feed is not a calendar, or it is cut off")
                ),
            )
        );
    });
}

#[test]
fn a_season_without_a_source_and_an_unknown_one_are_refused_with_a_reason() {
    run(async {
        let (app, user) = app_with_season("https://calendar.example/feed.ics").await;
        let add = ["seasons", "add", "--half", "spring", "--year", "2098"];
        app.command(ADMIN, &add).await.unwrap();
        let without = season_id(&app, &user, "VT-98").await;
        let without = sync_now(&app, &user, without, false).await;
        let unknown = sync_now(&app, &user, 999, false).await;
        let status_unknown = status_of(&app, &user, 999).await;
        assert_eq!(
            (without, unknown, status_unknown),
            (
                (400, json!({ "reason": "no_source" })),
                (404, json!({ "reason": "season_unknown" })),
                (404, json!({ "reason": "season_unknown" }))
            )
        );
    });
}

/// What the sync page is told of one season.
async fn status_of(app: &TestApp, caller: &Caller, id: i64) -> (u16, Value) {
    let answer = app.get(caller, &format!("/sync/seasons/{id}")).await;
    (answer.status, answer.body)
}

#[test]
fn a_user_with_games_sync_sees_a_seasons_settings_dates_and_last_ten_runs_newest_first() {
    run(async {
        let server = Server::start(|_| calendar_answer(&calendar(&["a"]))).await;
        let (app, user) = app_with_season(&format!("{}/?key=s3cret", server.address)).await;
        let id = season_id(&app, &user, "HT-98").await;
        let mut synced = Vec::new();
        for _ in 0..11 {
            synced.push(sync_now(&app, &user, id, false).await.1["id"].clone());
        }
        let (status, season) = status_of(&app, &user, id).await;
        let runs = season["runs"].as_array().expect("runs");
        let listed: Vec<Value> = runs.iter().map(|run| run["id"].clone()).collect();
        synced.reverse();
        synced.truncate(10);
        assert_eq!(
            (status, &season["source"], &season["sync_dates"], listed),
            (
                200,
                &json!({ "kind": "svenskalag", "team_suffix": "Example Club",
                         "cup_words": [], "timezone": "Europe/Stockholm" }),
                &json!([{ "date": "2098-07-01", "status": "planned" },
                        { "date": "2098-10-01", "status": "planned" }]),
                synced
            )
        );
        // Not the calendar's address, to anyone
        let admin = app.admin().await;
        for caller in [&user, &admin] {
            let body = status_of(&app, caller, id).await.1.to_string();
            assert!(!body.contains("s3cret") && !body.contains("url"), "{body}");
        }
    });
}

#[test]
fn a_failed_and_a_stopped_run_are_listed_with_their_error_text() {
    run(async {
        let feed = Arc::new(Mutex::new(calendar_answer(&calendar(&["a", "b", "c"]))));
        let served = feed.clone();
        let server = Server::start(move |_| served.lock().unwrap().clone()).await;
        let (app, user) = app_with_season(&server.address).await;
        let id = season_id(&app, &user, "HT-98").await;
        sync_now(&app, &user, id, false).await;
        *feed.lock().unwrap() = calendar_answer(&calendar(&["a"]));
        sync_now(&app, &user, id, false).await;
        *feed.lock().unwrap() = calendar_answer(b"<html>Log in</html>");
        sync_now(&app, &user, id, false).await;
        let (_, season) = status_of(&app, &user, id).await;
        let runs = season["runs"].as_array().expect("runs");
        let said: Vec<Value> = runs
            .iter()
            .map(|run| json!([run["result"], run["deleted"], run["error"]]))
            .collect();
        assert_eq!(
            said,
            [
                json!(["failed", 0, "the feed is not a calendar, or it is cut off"]),
                json!([
                    "stopped",
                    2,
                    "it would delete 2 of the 3 stored games from 2098-07-01 \
                       to 2098-12-31, which is more than half"
                ]),
                json!(["ok", 0, null]),
            ]
        );
    });
}

#[test]
fn only_an_admin_is_told_that_the_caller_is_one() {
    run(async {
        let (app, user) = app_with_season("https://calendar.example/feed.ics").await;
        let admin = app.admin().await;
        // With the list, so that the page knows it also without a season
        let told = |answer: Answer| answer.body["is_admin"].clone();
        assert_eq!(
            (
                told(app.get(&user, "/sync/seasons").await),
                told(app.get(&admin, "/sync/seasons").await)
            ),
            (json!(false), json!(true))
        );
    });
}

#[test]
fn a_run_shows_its_trigger_and_nothing_of_who_started_it_also_after_the_account_is_deleted() {
    run(async {
        let server = Server::start(|_| calendar_answer(&calendar(&["a"]))).await;
        let (app, user) = app_with_season(&server.address).await;
        let id = season_id(&app, &user, "HT-98").await;
        let (_, pressed) = sync_now(&app, &user, id, false).await;
        app.command(ADMIN, &["sync", "HT-98"]).await.unwrap();
        // What deleting an account leaves of it (ADR 0016)
        sqlx::query(
            "UPDATE skali.users SET status = 'deleted', deleted_at = now(), email = NULL,
                 display_name = NULL WHERE email = $1",
        )
        .bind(USER)
        .execute(app.db())
        .await
        .unwrap();
        let admin = app.admin().await;
        let (_, season) = status_of(&app, &admin, id).await;
        let fields = |run: &Value| {
            let run = run.as_object().expect("a run");
            run.keys().cloned().collect::<Vec<_>>()
        };
        let shown = [
            "added",
            "cancelled",
            "deleted",
            "error",
            "finished_at",
            "id",
            "result",
            "started_at",
            "trigger",
            "updated",
        ];
        let runs = season["runs"].as_array().expect("runs");
        let listed: Vec<_> = runs
            .iter()
            .map(|run| (run["trigger"].clone(), fields(run)))
            .collect();
        let shown: Vec<String> = shown.map(String::from).to_vec();
        assert_eq!(
            (listed, fields(&pressed)),
            (
                vec![
                    (json!("cli"), shown.clone()),
                    (json!("manual"), shown.clone())
                ],
                shown
            )
        );
    });
}

/// A server that answers once `release` is sent to, so that a sync is held
/// in its fetch.
async fn held_server() -> (Server, mpsc::Sender<()>) {
    let (release, released) = mpsc::channel();
    let released = Mutex::new(released);
    let server = Server::start(move |_| {
        // Ends also when the sender is gone. The worker hands its other tasks
        // on before it waits: left with them, it can stall the whole test
        let _ = tokio::task::block_in_place(|| released.lock().unwrap().recv());
        calendar_answer(&calendar(&["a"]))
    })
    .await;
    (server, release)
}

/// Returns once the server has been asked for the calendar.
async fn asked(server: &Server) {
    while server.requests().is_empty() {
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

#[test]
fn a_second_sync_while_one_fetches_is_answered_409() {
    run(async {
        let (server, release) = held_server().await;
        let (app, user) = app_with_season(&server.address).await;
        let id = season_id(&app, &user, "HT-98").await;
        let (first, second) = tokio::join!(sync_now(&app, &user, id, false), async {
            asked(&server).await;
            let second = sync_now(&app, &user, id, false).await;
            release.send(()).unwrap();
            second
        });
        assert_eq!(
            (first.0, second),
            (200, (409, json!({ "reason": "sync_running" })))
        );
    });
}

/// A closed page drops the request: the sync goes on, is logged and audited.
#[test]
fn a_sync_runs_to_its_end_when_the_request_is_dropped() {
    run(async {
        let (server, release) = held_server().await;
        let (app, user) = app_with_season(&server.address).await;
        let id = season_id(&app, &user, "HT-98").await;
        tokio::select! {
            answer = sync_now(&app, &user, id, false) => panic!("answered {answer:?}"),
            () = asked(&server) => {}
        }
        release.send(()).unwrap();
        let done = "SELECT count(*) FROM games.run r
             JOIN skali.audit_log a ON a.details->>'run' = r.id::text
             WHERE r.result = 'ok'";
        let mut logged = 0;
        for _ in 0..500 {
            logged = sqlx::query_scalar::<_, i64>(done)
                .fetch_one(app.db())
                .await
                .unwrap();
            if logged > 0 {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        assert_eq!(logged, 1);
    });
}

#[test]
fn a_calendar_that_cannot_be_fetched_gives_a_failed_run_and_changes_no_game() {
    run(async {
        let server = Server::start(|_| calendar_answer(&calendar(&["a"]))).await;
        let (app, user) = app_with_season(&server.address).await;
        let id = season_id(&app, &user, "HT-98").await;
        sync_now(&app, &user, id, false).await;
        let games = "SELECT to_json(g)::text FROM games.game g";
        let stored = || sqlx::query_scalar::<_, String>(games).fetch_all(app.db());
        let before = stored().await.unwrap();
        // Nothing listens there
        let source = [
            "seasons",
            "set-source",
            "HT-98",
            "--url",
            "https://127.0.0.1:1/",
        ];
        app.command(ADMIN, &source).await.unwrap();
        let (status, run) = sync_now(&app, &user, id, false).await;
        assert_eq!(
            (
                status,
                &run["result"],
                &run["error"],
                stored().await.unwrap()
            ),
            (
                200,
                &json!("failed"),
                &json!("could not connect to the calendar server"),
                before
            )
        );
    });
}

#[test]
fn a_manual_sync_is_in_the_audit_log_with_the_user_who_pressed() {
    run(async {
        let server = Server::start(|_| calendar_answer(&calendar(&["a"]))).await;
        let (app, user) = app_with_season(&server.address).await;
        let id = season_id(&app, &user, "HT-98").await;
        let (_, synced) = sync_now(&app, &user, id, false).await;
        let audited: Vec<(String, String)> = sqlx::query_as(
            "SELECT u.email, a.details->>'run' FROM skali.audit_log a
             JOIN skali.users u ON u.id = a.actor_user_id
             WHERE a.action = 'games.season.synced'",
        )
        .fetch_all(app.db())
        .await
        .unwrap();
        assert_eq!(audited, [(USER.to_string(), synced["id"].to_string())]);
    });
}

/// Every log line of the thread, at the most talkative level.
#[derive(Clone, Default)]
pub(crate) struct Logged(pub(crate) Arc<Mutex<Vec<u8>>>);

impl io::Write for Logged {
    fn write(&mut self, line: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(line);
        Ok(line.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn no_answer_log_line_run_or_audit_entry_holds_the_address_or_a_redirect_target() {
    let logged = Logged::default();
    let writer = logged.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_max_level(tracing::Level::TRACE)
        .with_writer(move || writer.clone())
        .finish();
    // reqwest and rustls log through `log`
    tracing_log::LogTracer::init().expect("no other logger in this test binary");
    let _default = tracing::subscriber::set_default(subscriber);
    // On one thread, so that the lines of every task are caught
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let said = runtime.block_on(async {
        let server = Server::start(|path| match path {
            "/path-s3cret?key=query-s3cret" => answer(
                "302 Found",
                "Location: /target-s3cret?key=other-s3cret\r\n",
                b"",
            ),
            "/fails-s3cret" => answer("500 Internal Server Error", "", b""),
            _ => calendar_answer(&calendar(&["a"])),
        })
        .await;
        let url = format!("{}/path-s3cret?key=query-s3cret", server.address);
        let (app, user) = app_with_season(&url).await;
        let id = season_id(&app, &user, "HT-98").await;
        let mut said = Vec::new();
        let sync = ["sync", "HT-98"];
        for url in [
            url,
            format!("{}/fails-s3cret", server.address),
            "https://127.0.0.1:1/path-s3cret?key=query-s3cret".to_string(),
        ] {
            let source = ["seasons", "set-source", "HT-98", "--url", &url];
            said.push(format!("{:?}", app.command(ADMIN, &source).await));
            said.push(format!("{:?}", sync_now(&app, &user, id, false).await));
            said.push(format!("{:?}", app.command(ADMIN, &sync).await));
        }
        let kept: Vec<String> = sqlx::query_scalar(
            "SELECT to_json(a)::text FROM skali.audit_log a
             UNION ALL SELECT to_json(r)::text FROM games.run r",
        )
        .fetch_all(app.db())
        .await
        .unwrap();
        said.extend(kept);
        assert_eq!(server.requests().len(), 6, "each sync asked the server");
        said.join("\n")
    });
    let lines = String::from_utf8(logged.0.lock().unwrap().clone()).unwrap();
    assert!(
        lines.contains("starting new connection"),
        "the libraries' lines are caught"
    );
    for (name, text) in [("output", &said), ("log", &lines)] {
        let leak = text.lines().find(|line| line.contains("s3cret"));
        assert_eq!(leak, None, "in the {name}");
    }
}

/// A running sync holds the season's lock; here the test holds it instead.
#[test]
fn a_season_whose_sync_is_running_is_not_deleted() {
    run(async {
        let (app, _) = app_with_season("https://calendar.example/feed.ics").await;
        let admin = app.admin().await;
        let id = season_id(&app, &admin, "HT-98").await;
        let mut syncing = app.db().begin().await.unwrap();
        assert!(crate::repo::lock_sync(&mut syncing, id).await.unwrap());
        // The limits only keep a delete that waited for the lock from
        // hanging the test
        let limit = Duration::from_secs(30);
        let path = format!("/admin/seasons/{id}");
        let route = app.send(&admin, "DELETE", &path, json!(null));
        let route = tokio::time::timeout(limit, route).await.expect("no wait");
        let command = ["seasons", "remove", "HT-98", "--yes"];
        let command = app.command(ADMIN, &command);
        let command = tokio::time::timeout(limit, command).await.expect("no wait");
        let left: (i64, i64) = sqlx::query_as(
            "SELECT (SELECT count(*) FROM games.season),
                 (SELECT count(*) FROM skali.audit_log WHERE action = 'games.season.deleted')",
        )
        .fetch_one(app.db())
        .await
        .unwrap();
        assert_eq!(
            (route.status, route.body, command, left),
            (
                409,
                json!({ "reason": "sync_running" }),
                Err(
                    "HT-98: a sync of the season is running, so nothing is deleted. \
                     Try again in a minute."
                        .to_string()
                ),
                (1, 0)
            )
        );
    });
}

/// A sync reads its season before it takes the lock, and the season can be
/// deleted in between.
#[test]
fn a_sync_of_a_season_deleted_just_before_is_refused_and_reads_no_feed() {
    run(async {
        let (app, _) = app_with_season("https://calendar.example/feed.ics").await;
        let admin = app.admin().await;
        let seasons = crate::repo::list(app.db()).await.unwrap();
        let season = &seasons[0];
        let path = format!("/admin/seasons/{}", season.id);
        app.send(&admin, "DELETE", &path, json!(null)).await;
        let feed = async { panic!("the calendar of a deleted season was asked for") };
        let by = By {
            trigger: Trigger::Manual,
            actor: None,
            confirmed: false,
        };
        let synced = sync::sync(app.db(), season, feed, by, chrono::Utc::now()).await;
        assert!(
            matches!(synced, Err(SyncError::SeasonUnknown)),
            "{synced:?}"
        );
    });
}
