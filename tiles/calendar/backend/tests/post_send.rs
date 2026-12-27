//! Previewing and sending the weekend post from its tile, through skali's real
//! router.

mod common;

use chrono::NaiveDate;
use common::{app, next_weekend, TWO};
use skali_module_api::serde_json::Value;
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
fn the_preview_without_a_background_says_why_there_is_no_picture() {
    run(async {
        let (app, admin) = app().await;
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
