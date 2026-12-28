//! The note on the Weekend post tile's card, through skali's real panel.

mod common;

use chrono::{Datelike, Days, NaiveDate};
use common::{app, next_weekend, TWO};
use skali_module_api::serde_json::Value;
use skali_module_api::MailState;
use skali_testing::{json, run, Caller, TestApp};

/// A background of 320 by 240.
const PNG: &[u8] = include_bytes!("fixtures/background.png");
const BOB: &str = "bob@club.example";

/// An app with all that a post needs: two home games, a background and a
/// recipient. Also the admin, the Saturday and the rows.
async fn ready() -> (TestApp, Caller, NaiveDate, Vec<String>) {
    let (app, admin) = app().await;
    let (saturday, rows) = next_weekend(&app, &TWO).await;
    app.post_file(&admin, "/admin/weekend-post/background", PNG.to_vec())
        .await;
    let body = json!({ "address": "ann@club.example" });
    let added = app
        .send(&admin, "POST", "/admin/weekend-post/mail/recipients", body)
        .await;
    assert_eq!(added.status, 201);
    (app, admin, saturday, rows)
}

/// A user granted the Weekend post tile and nothing else.
async fn poster(app: &TestApp) -> Caller {
    let bob = app.user(BOB).await;
    app.grant_to_user("weekend-post", BOB).await;
    bob
}

/// The note on the caller's Weekend post card.
async fn note(app: &TestApp, caller: &Caller) -> Value {
    let panel = app.panel(caller).await.body;
    panel["sections"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|section| section["tiles"].as_array().unwrap())
        .find(|tile| tile["id"] == "weekend-post")
        .expect("the tile is on the panel")["note"]
        .clone()
}

/// The two days of the weekend, as `16–17 August` or `31 May–1 June`.
fn days(saturday: NaiveDate) -> String {
    let sunday = saturday + Days::new(1);
    let first = if saturday.month() == sunday.month() {
        saturday.day().to_string()
    } else {
        saturday.format("%-d %B").to_string()
    };
    format!("{first}–{}", sunday.format("%-d %B"))
}

#[test]
fn whoever_may_send_reads_the_weekend_and_its_home_games() {
    run(async {
        let (app, _, saturday, _) = ready().await;
        let bob = poster(&app).await;
        let text = format!("{}: 2 home games", days(saturday));
        assert_eq!(
            note(&app, &bob).await,
            json!({ "text": text, "tone": "neutral" })
        );
    });
}

#[test]
fn a_visitor_of_a_public_grant_reads_no_note() {
    run(async {
        let (app, _, _, _) = ready().await;
        app.grant_to_public("weekend-post").await;
        assert_eq!(note(&app, &app.anonymous()).await, Value::Null);
    });
}

#[test]
fn a_weekend_that_was_sent_says_for_which_days() {
    run(async {
        let (app, admin, saturday, rows) = ready().await;
        let body = json!({ "rows": rows, "saturday": saturday, "sent_at": null });
        let sent = app
            .send(&admin, "POST", "/weekend-post/mail/send-to-all", body)
            .await;
        assert_eq!(sent.status, 200);
        let text = format!("Sent for {}", days(saturday));
        assert_eq!(
            note(&app, &admin).await,
            json!({ "text": text, "tone": "neutral" })
        );
    });
}

#[test]
fn a_missing_setting_is_said_in_the_language_in_force() {
    run(async {
        let (app, admin, _, _) = ready().await;
        app.set_mail_state(MailState::NotConfigured);
        let english = note(&app, &admin).await;
        app.set_language("sv").await;
        let swedish = note(&app, &admin).await;
        assert_eq!(
            [english, swedish],
            [
                json!({ "text": "Not ready: settings missing", "tone": "attention" }),
                json!({ "text": "Inte klart: inställningar saknas", "tone": "attention" }),
            ]
        );
    });
}
