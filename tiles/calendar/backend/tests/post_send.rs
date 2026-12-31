//! Previewing and sending the weekend post from its tile, through skali's real
//! router.

mod common;

use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use chrono::NaiveDate;
use common::{app, next_weekend, ADMIN, TWO};
use skali_module_api::serde_json::{self, Value};
use skali_module_api::{sqlx, MailState};
use skali_testing::{json, run, Caller, TestApp};

const PREVIEW: &str = "/weekend-post/mail/preview";
const TO_ME: &str = "/weekend-post/mail/send-to-me";
const TO_ALL: &str = "/weekend-post/mail/send-to-all";
const SENDINGS: &str = "/weekend-post/mail/sendings";
const RECIPIENTS: &str = "/admin/weekend-post/mail/recipients";
const BOB: &str = "bob@club.example";

/// A background of 320 by 240.
const PNG: &[u8] = include_bytes!("fixtures/background.png");

/// An app with next weekend's two home games, a background and one recipient,
/// so that nothing stops a send: the admin, the Saturday and the rows.
async fn ready() -> (TestApp, Caller, NaiveDate, Vec<String>) {
    let (app, admin) = app().await;
    app.set_language("sv").await;
    let (saturday, rows) = next_weekend(&app, &TWO).await;
    let uploaded = app
        .post_file(&admin, "/admin/weekend-post/background", PNG.to_vec())
        .await;
    assert_eq!(uploaded.status, 204);
    add(&app, &admin, "ann@club.example").await;
    (app, admin, saturday, rows)
}

async fn add(app: &TestApp, admin: &Caller, address: &str) {
    let body = json!({ "address": address });
    let added = app.send(admin, "POST", RECIPIENTS, body).await;
    assert_eq!(added.status, 201);
}

/// A user granted the Weekend post tile and nothing else.
async fn poster(app: &TestApp) -> Caller {
    let bob = app.user(BOB).await;
    app.grant_to_user("weekend-post", BOB).await;
    bob
}

/// The body of a send to everyone that has seen no earlier sending.
fn everyone(rows: &[String], saturday: NaiveDate) -> Value {
    json!({ "rows": rows, "saturday": saturday, "sent_at": null })
}

#[test]
fn a_grant_of_weekend_post_previews_sends_and_reads_the_sendings_and_changes_nothing() {
    run(async {
        let (app, _, saturday, rows) = ready().await;
        let bob = poster(&app).await;
        let body = json!({ "rows": rows });
        let mut allowed = Vec::new();
        for (path, body) in [
            (PREVIEW, body.clone()),
            (TO_ME, body),
            (TO_ALL, everyone(&rows, saturday)),
        ] {
            allowed.push(app.send(&bob, "POST", path, body).await.status);
        }
        allowed.push(app.get(&bob, SENDINGS).await.status);
        let mut refused = Vec::new();
        for (method, path) in [
            ("GET", "/admin/weekend-post/mail"),
            ("PUT", "/admin/weekend-post/mail"),
            ("PUT", "/admin/weekend-post/settings"),
            ("POST", RECIPIENTS),
            ("DELETE", "/admin/weekend-post/mail/recipients/1"),
        ] {
            refused.push(app.send(&bob, method, path, json!({})).await.status);
        }
        assert_eq!((allowed, refused), (vec![200; 4], vec![403; 5]));
    });
}

#[test]
fn one_not_logged_in_previews_and_sends_nothing_also_with_a_public_grant() {
    run(async {
        let (app, _, saturday, rows) = ready().await;
        app.grant_to_public("weekend-post").await;
        let visitor = app.anonymous();
        let mut statuses = Vec::new();
        for path in [PREVIEW, TO_ME, TO_ALL] {
            let body = everyone(&rows, saturday);
            statuses.push(app.send(&visitor, "POST", path, body).await.status);
        }
        statuses.push(app.get(&visitor, SENDINGS).await.status);
        assert_eq!((statuses, app.outbox().len()), (vec![401; 4], 0));
    });
}

#[test]
fn the_preview_gives_the_mail_as_it_will_arrive_and_the_checks() {
    run(async {
        let (app, admin, saturday, rows) = ready().await;
        add(&app, &admin, "bo@club.example").await;
        let bob = poster(&app).await;
        let body = json!({ "rows": rows, "text": "Come and see" });
        let mail = app.send(&bob, "POST", PREVIEW, body).await.body;
        let subject = mail["subject"].as_str().unwrap();
        let has_picture = mail["png_base64"].is_string();
        assert_eq!(
            (
                &mail["saturday"],
                &mail["from"],
                &mail["recipients"],
                subject.starts_with("Hemmamatcher helgen "),
                &mail["text"],
                has_picture,
                &mail["picture_refused"],
                &mail["no_picture_line"],
                &mail["checks"],
            ),
            (
                &json!(saturday),
                &json!("noreply@example.org"),
                &json!({ "count": 2, "addresses": ["ann@club.example", "bo@club.example"] }),
                true,
                &json!("Här är veckans inlägg om hemmamatcherna.\n\nCome and see"),
                true,
                &json!(null),
                &json!(null),
                &json!([]),
            )
        );
    });
}

#[test]
fn the_preview_shows_the_sender_s_name_with_the_address() {
    run(async {
        let (app, admin, _, rows) = ready().await;
        app.set_mail_sender_name("Example Club");

        let mail = app
            .send(&admin, "POST", PREVIEW, json!({ "rows": rows }))
            .await;

        assert_eq!(mail.body["from"], "Example Club <noreply@example.org>");
    });
}

#[test]
fn the_preview_without_a_background_says_why_there_is_no_picture() {
    run(async {
        let (app, admin) = app().await;
        app.set_language("sv").await;
        let (_, rows) = next_weekend(&app, &TWO).await;
        add(&app, &admin, "ann@club.example").await;
        let body = json!({ "rows": rows });
        let mail = app.send(&admin, "POST", PREVIEW, body).await.body;
        let line = "Bilden kunde inte göras: det finns ingen bakgrundsbild.";
        assert_eq!(
            (
                &mail["png_base64"],
                &mail["picture_refused"],
                &mail["no_picture_line"],
                mail["text"].as_str().unwrap().contains(line),
                &mail["checks"],
            ),
            (
                &json!(null),
                &json!("no_background"),
                &json!(line),
                true,
                &json!([{ "code": "no_background", "blocks": true }]),
            )
        );
    });
}

/// What a send answers: its status and why it was refused.
async fn pressed(app: &TestApp, caller: &Caller, path: &str, body: &Value) -> (u16, Value) {
    let answer = app.send(caller, "POST", path, body.clone()).await;
    (answer.status, answer.body["reason"].clone())
}

/// How many sendings are recorded.
async fn recorded(app: &TestApp) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM calendar.post_sending")
        .fetch_one(app.db())
        .await
        .unwrap()
}

/// The answers to "to me" and "to everyone" of `body`, what was mailed and
/// what was recorded.
async fn both(app: &TestApp, admin: &Caller, body: Value) -> ([(u16, Value); 2], usize, i64) {
    let answers = [
        pressed(app, admin, TO_ME, &body).await,
        pressed(app, admin, TO_ALL, &body).await,
    ];
    (answers, app.outbox().len(), recorded(app).await)
}

fn stopped(code: &str) -> ([(u16, Value); 2], usize, i64) {
    let answer = (409, json!(code));
    ([answer.clone(), answer], 0, 0)
}

#[test]
fn mail_that_is_not_set_up_stops_every_send() {
    run(async {
        let (app, admin, saturday, rows) = ready().await;
        let body = everyone(&rows, saturday);
        app.set_mail_state(MailState::NotConfigured);
        let none = both(&app, &admin, body.clone()).await;
        app.set_mail_state(MailState::PasswordUnreadable);
        let unreadable = both(&app, &admin, body).await;
        assert_eq!(
            (none, unreadable),
            (
                stopped("mail_not_configured"),
                stopped("mail_password_unreadable")
            )
        );
    });
}

#[test]
fn a_post_without_rows_or_a_picture_is_not_sent() {
    run(async {
        let (app, admin, saturday, rows) = ready().await;
        let no_rows = both(&app, &admin, everyone(&[], saturday)).await;
        let long = "North ".repeat(10);
        let mut too_wide = everyone(&rows, saturday);
        too_wide["names"] = json!({ rows[0].as_str(): { "away": long } });
        let checks = app.send(&admin, "POST", PREVIEW, too_wide.clone()).await;
        let too_wide = both(&app, &admin, too_wide).await;
        assert_eq!(
            (no_rows, too_wide, &checks.body["checks"][0]["side"]),
            (
                stopped("no_rows"),
                stopped("row_too_wide_for_area"),
                &json!("away")
            )
        );
    });
}

#[test]
fn a_weekend_without_home_games_or_a_background_stops_every_send() {
    run(async {
        let (app, admin) = app().await;
        add(&app, &admin, "ann@club.example").await;
        let weekend = app.get(&admin, "/weekend-post/weekend").await.body;
        let saturday = weekend["saturday"].as_str().unwrap().parse().unwrap();
        let no_games = both(&app, &admin, everyone(&[], saturday)).await;
        let (_, rows) = next_weekend(&app, &TWO).await;
        let no_background = both(&app, &admin, everyone(&rows, saturday)).await;
        assert_eq!(
            (no_games, no_background),
            (stopped("no_home_games"), stopped("no_background"))
        );
    });
}

#[test]
fn an_empty_list_stops_a_send_to_everyone_and_not_one_to_me() {
    run(async {
        let (app, admin, saturday, rows) = ready().await;
        let first = app.get(&admin, "/admin/weekend-post/mail").await.body;
        let path = format!("{RECIPIENTS}/{}", first["recipients"][0]["id"]);
        app.send(&admin, "DELETE", &path, json!({})).await;
        let body = everyone(&rows, saturday);
        let (answers, mailed, recorded) = both(&app, &admin, body).await;
        assert_eq!(
            (answers, mailed, recorded),
            ([(200, json!(null)), (409, json!("no_recipients"))], 1, 0)
        );
    });
}

#[test]
fn a_test_inbox_and_an_earlier_sending_are_told_and_stop_nothing() {
    run(async {
        let (app, _, saturday, rows) = ready().await;
        app.set_mail_state(MailState::TestInbox);
        let bob = poster(&app).await;
        let body = everyone(&rows, saturday);
        let first = pressed(&app, &bob, TO_ALL, &body).await.0;
        let mut checks = app.send(&bob, "POST", PREVIEW, body.clone()).await.body["checks"].clone();
        let sent_at = checks[1]
            .as_object_mut()
            .unwrap()
            .remove("sent_at")
            .unwrap();
        let mut again = body;
        again["sent_at"] = sent_at;
        let second = pressed(&app, &bob, TO_ALL, &again).await.0;
        assert_eq!(
            (first, checks, second),
            (
                200,
                json!([
                    { "code": "test_inbox", "blocks": false },
                    { "code": "sent_already", "blocks": false, "by": "bob", "reached": 1 },
                ]),
                200
            )
        );
    });
}

#[test]
fn a_sending_of_the_weekly_mail_is_said_to_be_by_nobody() {
    run(async {
        let (app, admin, saturday, rows) = ready().await;
        sqlx::query(
            "INSERT INTO calendar.post_sending (saturday, result, reached)
             VALUES ($1, 'sent', '{1,2}')",
        )
        .bind(saturday)
        .execute(app.db())
        .await
        .unwrap();
        let body = json!({ "rows": rows });
        let check = app.send(&admin, "POST", PREVIEW, body).await.body["checks"][0].clone();
        assert_eq!(
            (&check["code"], check.get("by"), &check["reached"]),
            (&json!("sent_already"), Some(&json!(null)), &json!(2))
        );
    });
}

#[test]
fn what_the_preview_shows_is_what_is_mailed() {
    run(async {
        let (app, admin, saturday, rows) = ready().await;
        let mut body = everyone(&rows[..1], saturday);
        body["names"] = json!({ rows[0].as_str(): { "away": "Norr" } });
        body["text"] = json!("Words of my own");
        let shown = app.send(&admin, "POST", PREVIEW, body.clone()).await.body;
        app.send(&admin, "POST", TO_ALL, body).await;
        let mail = app.outbox().remove(0);
        let picture = shown["png_base64"].as_str().unwrap();
        assert_eq!(
            (
                json!(mail.subject),
                json!(mail.text),
                BASE64.encode(&mail.attachments[0].bytes) == picture
            ),
            (shown["subject"].clone(), shown["text"].clone(), true)
        );
    });
}

#[test]
fn a_text_over_5000_characters_is_refused() {
    run(async {
        let (app, admin, saturday, rows) = ready().await;
        let mut body = everyone(&rows, saturday);
        body["text"] = json!("ö".repeat(5001));
        let mut answers = Vec::new();
        for path in [PREVIEW, TO_ME, TO_ALL] {
            answers.push(pressed(&app, &admin, path, &body).await);
        }
        body["text"] = json!("ö".repeat(5000));
        let fits = pressed(&app, &admin, TO_ME, &body).await.0;
        assert_eq!(
            (answers, fits),
            (vec![(400, json!("text_too_long")); 3], 200)
        );
    });
}

#[test]
fn to_me_reaches_the_caller_only_and_to_everyone_is_recorded_with_who_sent_it() {
    run(async {
        let (app, _, saturday, rows) = ready().await;
        let bob = poster(&app).await;
        let body = everyone(&rows, saturday);
        app.send(&bob, "POST", TO_ME, body.clone()).await;
        let to: Vec<_> = app.outbox().into_iter().map(|mail| mail.to).collect();
        let after_me = recorded(&app).await;
        app.send(&bob, "POST", TO_ALL, body).await;
        let sendings = app.get(&bob, SENDINGS).await.body["sendings"].clone();
        assert_eq!(
            (to, after_me, sendings),
            (
                vec![vec![BOB.to_string()]],
                0,
                json!([{ "saturday": saturday, "result": "sent", "reason": null, "by": "bob" }])
            )
        );
    });
}

#[test]
fn the_audit_says_who_sent_to_everyone_how_many_names_were_changed_and_sends_to_me() {
    run(async {
        let (app, _, saturday, rows) = ready().await;
        let bob = poster(&app).await;
        let mut body = everyone(&rows, saturday);
        body["names"] = json!({ rows[0].as_str(): { "away": "Norr", "home": "P" } });
        app.send(&bob, "POST", TO_ME, body.clone()).await;
        app.send(&bob, "POST", TO_ALL, body).await;
        let bob_id: i64 = sqlx::query_scalar("SELECT id FROM skali.users WHERE email = $1")
            .bind(BOB)
            .fetch_one(app.db())
            .await
            .unwrap();
        let entries: Vec<(String, String)> = sqlx::query_as(
            "SELECT action, details::text FROM skali.audit_log
             WHERE action LIKE 'calendar.weekend_post.sent%' ORDER BY id",
        )
        .fetch_all(app.db())
        .await
        .unwrap();
        let entries: Vec<(String, Value)> = entries
            .into_iter()
            .map(|(action, details)| (action, serde_json::from_str(&details).unwrap()))
            .collect();
        assert_eq!(
            entries,
            [
                ("calendar.weekend_post.sent_to_me".to_string(), json!({})),
                (
                    "calendar.weekend_post.sent_to_everyone".to_string(),
                    json!({
                        "recipients": 1,
                        "sent": 1,
                        "failed": 0,
                        "again": false,
                        "by": bob_id,
                        "names_changed": 2
                    })
                ),
            ]
        );
    });
}

/// What the command says before anything else when there is nothing to tell.
const NO_CHECKS: &str = "checks: nothing to report";

#[test]
fn the_command_prints_the_checks_and_then_mails_the_caller_only() {
    run(async {
        let (app, _, _, _) = ready().await;
        poster(&app).await;
        app.set_mail_state(MailState::TestInbox);
        let said = app.command(BOB, &["post", "send"]).await;
        let to: Vec<_> = app.outbox().into_iter().map(|mail| mail.to).collect();
        let expected = "checks:\n\
            - test_inbox: the mail server is a test inbox: nobody gets the mail\n\
            bob@club.example: sent";
        assert_eq!(
            (said, to, recorded(&app).await),
            (Ok(expected.to_string()), vec![vec![BOB.to_string()]], 0)
        );
    });
}

#[test]
fn the_command_stops_on_a_blocking_check() {
    run(async {
        let (app, admin) = app().await;
        next_weekend(&app, &TWO).await;
        add(&app, &admin, "ann@club.example").await;
        let said = app
            .command(ADMIN, &["post", "send", "--to-everyone", "--yes"])
            .await;
        let expected = "checks:\n\
            - no_background: there is no background picture\n\
            nothing was sent";
        assert_eq!(
            (said, app.outbox().len(), recorded(&app).await),
            (Err(expected.to_string()), 0, 0)
        );
    });
}

#[test]
fn the_command_says_in_words_why_what_was_asked_is_refused() {
    run(async {
        let (app, _, _, rows) = ready().await;
        let other = rows[1].clone();
        let file = std::env::temp_dir().join(format!("post-long-{}.txt", std::process::id()));
        std::fs::write(&file, "x".repeat(5001)).unwrap();
        let asked: [Vec<String>; 4] = [
            vec!["--rows".into(), "abc".into()],
            vec!["--name".into(), format!("{}:home=", rows[0])],
            vec![
                "--rows".into(),
                rows[0].clone(),
                "--name".into(),
                format!("{other}:away=Norr"),
            ],
            vec!["--text-file".into(), file.to_str().unwrap().into()],
        ];
        let mut said = Vec::new();
        for flags in &asked {
            let args: Vec<&str> = ["post", "send"]
                .into_iter()
                .chain(flags.iter().map(String::as_str))
                .collect();
            said.push(app.command(ADMIN, &args).await);
        }
        std::fs::remove_file(&file).unwrap();
        let nothing = |why: String| Err(format!("nothing was sent: {why}"));
        assert_eq!(
            (said, app.outbox().len()),
            (
                vec![
                    nothing(
                        "abc in --rows is not among this weekend's home games; leave --rows \
                         out to send them all"
                            .into()
                    ),
                    nothing("a name in --name is 1 to 60 characters".into()),
                    nothing(format!(
                        "--name: row {other} is not in the post; add it to --rows"
                    )),
                    nothing("the text is longer than 5000 characters".into()),
                ],
                0
            )
        );
    });
}

#[test]
fn the_command_mails_everyone_only_with_yes() {
    run(async {
        let (app, _, saturday, _) = ready().await;
        let send = ["post", "send", "--to-everyone"];
        let asked = app.command(ADMIN, &send).await;
        let before = (app.outbox().len(), recorded(&app).await);
        let sent = app.command(ADMIN, &[&send[..], &["--yes"]].concat()).await;
        let question = format!(
            "{NO_CHECKS}\nthe post of {saturday} would be mailed to 1 recipient(s). Run it \
             again with --yes if that is right."
        );
        assert_eq!(
            (asked, before, sent, recorded(&app).await),
            (
                Err(question),
                (0, 0),
                Ok(format!("{NO_CHECKS}\nann@club.example: sent")),
                1
            )
        );
    });
}

#[test]
fn the_command_takes_the_rows_the_shorter_names_and_the_text() {
    run(async {
        let (app, _, _, rows) = ready().await;
        let preview = json!({ "rows": rows[..1] });
        let written = app.admin().await;
        let written = app.send(&written, "POST", PREVIEW, preview).await.body;
        let name = format!("{}:away=Norr", rows[0]);
        let send = ["post", "send", "--rows", &rows[0], "--name", &name];
        app.command(ADMIN, &send).await.unwrap();
        let file = std::env::temp_dir().join(format!("post-send-{}.txt", std::process::id()));
        std::fs::write(&file, "Words of my own").unwrap();
        let own = ["post", "send", "--text-file", file.to_str().unwrap()];
        app.command(ADMIN, &own).await.unwrap();
        std::fs::remove_file(&file).unwrap();
        let mails = app.outbox();
        let ticked = written["text"]
            .as_str()
            .unwrap()
            .replace("North IF", "Norr");
        assert_eq!(
            (
                &mails[0].text,
                mails[1].text.ends_with("\n\nWords of my own")
            ),
            (&ticked, true)
        );
    });
}

#[test]
fn a_grant_of_weekend_post_draws_nothing_with_the_command() {
    run(async {
        let (app, _, _, _) = ready().await;
        poster(&app).await;
        let render = ["post", "render", "--out", "unused.png"];
        let refused = app.command(BOB, &render).await;
        assert_eq!(
            refused,
            Err("rendering takes calendar.post.configure".to_string())
        );
    });
}
