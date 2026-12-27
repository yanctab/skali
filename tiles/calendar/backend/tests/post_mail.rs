//! The settings of the weekly mail of the weekend post and its recipients,
//! through skali's real router.

mod common;

use common::{app, mail_weekend, ADMIN, TWO};
use skali_module_api::serde_json::{self, Value};
use skali_module_api::sqlx;
use skali_testing::{json, run, Caller, TestApp};

const MAIL: &str = "/admin/weekend-post/mail";

/// What is saved, without the recipients.
fn saved(body: &Value) -> [&Value; 3] {
    ["enabled", "weekday", "subject_template"].map(|key| &body[key])
}

#[test]
fn the_mail_is_off_on_sundays_until_saved_and_keeps_what_is_saved() {
    run(async {
        let (app, admin) = app().await;
        let fresh = app.get(&admin, MAIL).await.body;
        let change = json!({ "enabled": true, "weekday": 5, "subject_template": "Games {datum}" });
        let put = app.send(&admin, "PUT", MAIL, change).await.status;
        let kept = app.get(&admin, MAIL).await.body;
        assert_eq!(
            (saved(&fresh), put, saved(&kept)),
            (
                [
                    &json!(false),
                    &json!(7),
                    &json!("Hemmamatcher helgen {datum}")
                ],
                200,
                [&json!(true), &json!(5), &json!("Games {datum}")]
            )
        );
    });
}

#[test]
fn a_weekday_or_subject_that_cannot_be_used_is_refused_and_nothing_is_saved() {
    run(async {
        let (app, admin) = app().await;
        let mut refused = Vec::new();
        for change in [
            json!({ "enabled": true, "weekday": 0 }),
            json!({ "enabled": true, "weekday": 8 }),
            json!({ "enabled": true, "subject_template": "  " }),
            json!({ "enabled": true, "subject_template": "Games {date}" }),
            json!({ "enabled": true, "subject_template": "Games {datum" }),
            json!({ "enabled": true, "subject_template": "Games datum}" }),
            json!({ "enabled": true, "subject_template": "Games {da{datum}" }),
        ] {
            let answer = app.send(&admin, "PUT", MAIL, change).await;
            refused.push((answer.status, answer.body["reason"].clone()));
        }
        let kept = app.get(&admin, MAIL).await.body;
        assert_eq!(
            (refused, &kept["enabled"]),
            (
                vec![
                    (400, json!("weekday_invalid")),
                    (400, json!("weekday_invalid")),
                    (400, json!("subject_empty")),
                    (400, json!("subject_placeholder_unknown")),
                    (400, json!("subject_brace_stray")),
                    (400, json!("subject_brace_stray")),
                    (400, json!("subject_brace_stray")),
                ],
                &json!(false)
            )
        );
    });
}

const RECIPIENTS: &str = "/admin/weekend-post/mail/recipients";

async fn add(app: &TestApp, admin: &Caller, address: &str) -> (u16, Value) {
    let answer = app
        .send(admin, "POST", RECIPIENTS, json!({ "address": address }))
        .await;
    (answer.status, answer.body["reason"].clone())
}

async fn addresses(app: &TestApp, admin: &Caller) -> Vec<Value> {
    let body = app.get(admin, MAIL).await.body;
    body["recipients"]
        .as_array()
        .unwrap()
        .iter()
        .map(|recipient| recipient["address"].clone())
        .collect()
}

#[test]
fn a_recipient_is_added_without_the_spaces_around_it_and_can_be_removed() {
    run(async {
        let (app, admin) = app().await;
        let added = add(&app, &admin, " Someone@club.example ").await.0;
        add(&app, &admin, "other@club.example").await;
        let listed = addresses(&app, &admin).await;
        let first = app.get(&admin, MAIL).await.body["recipients"][0]["id"].clone();
        let path = format!("{RECIPIENTS}/{first}");
        let mut removals = Vec::new();
        for _ in 0..2 {
            removals.push(app.send(&admin, "DELETE", &path, json!({})).await.status);
        }
        assert_eq!(
            (added, listed, removals, addresses(&app, &admin).await),
            (
                201,
                vec![json!("Someone@club.example"), json!("other@club.example")],
                vec![204, 404],
                vec![json!("other@club.example")]
            )
        );
    });
}

#[test]
fn a_malformed_or_repeated_recipient_is_refused() {
    run(async {
        let (app, admin) = app().await;
        add(&app, &admin, "someone@club.example").await;
        let mut refused = Vec::new();
        for address in [
            "",
            "someone",
            "@club.example",
            "a b@club.example",
            "a@club.example, b@club.example",
            "Name <a@club.example>",
            "a@-club.example",
            "a@club..example",
            "SomeOne@Club.Example",
        ] {
            refused.push(add(&app, &admin, address).await);
        }
        let mut expected = vec![(400, json!("address_invalid")); 8];
        expected.push((409, json!("recipient_taken")));
        assert_eq!(
            (refused, addresses(&app, &admin).await.len()),
            (expected, 1)
        );
    });
}

#[test]
fn the_51st_recipient_is_refused() {
    run(async {
        let (app, admin) = app().await;
        for number in 1..=50 {
            add(&app, &admin, &format!("r{number}@club.example")).await;
        }
        let refused = add(&app, &admin, "r51@club.example").await;
        assert_eq!(
            (refused, addresses(&app, &admin).await.len()),
            ((409, json!("recipients_full")), 50)
        );
    });
}

#[test]
fn only_those_with_weekend_post_admin_read_or_change_the_mail_and_its_recipients() {
    run(async {
        let (app, admin) = app().await;
        add(&app, &admin, "someone@club.example").await;
        let visitor = app.anonymous();
        let bob = app.user("bob@club.example").await;
        for tile in ["calendar", "calendar-sync", "calendar-edit", "weekend-post"] {
            app.grant_to_user(tile, "bob@club.example").await;
        }
        let first = app.get(&admin, MAIL).await.body["recipients"][0]["id"].clone();
        let one = format!("{RECIPIENTS}/{first}");
        let calls = [
            ("GET", MAIL),
            ("PUT", MAIL),
            ("POST", RECIPIENTS),
            ("DELETE", one.as_str()),
        ];
        let mut statuses = Vec::new();
        for (method, path) in calls {
            let body = json!({ "enabled": true, "address": "more@club.example" });
            statuses.push((
                app.send(&visitor, method, path, body.clone()).await.status,
                app.send(&bob, method, path, body).await.status,
            ));
        }
        app.grant_to_user("weekend-post-admin", "bob@club.example")
            .await;
        let granted = app.get(&bob, MAIL).await;
        assert_eq!(
            (statuses, granted.status, &granted.body["enabled"]),
            (vec![(401, 403); 4], 200, &json!(false))
        );
    });
}

/// The audit entries of the mail: the action, the target and the whole entry.
async fn audited(app: &TestApp) -> Vec<(String, String, String)> {
    sqlx::query_as(
        "SELECT action, concat(target_kind, ' ', target_id), to_json(a)::text
         FROM skali.audit_log a WHERE action LIKE 'calendar.weekend_post.%' ORDER BY id",
    )
    .fetch_all(app.db())
    .await
    .unwrap()
}

#[test]
fn the_audit_log_says_a_recipient_was_added_or_removed_and_never_which_address() {
    run(async {
        let (app, admin) = app().await;
        // In the subject too, which is free text
        let change = json!({ "subject_template": "For someone@club.example" });
        app.send(&admin, "PUT", MAIL, change).await;
        add(&app, &admin, "someone@club.example").await;
        add(&app, &admin, "someone@club.example").await;
        let id = app.get(&admin, MAIL).await.body["recipients"][0]["id"].to_string();
        let path = format!("{RECIPIENTS}/{id}");
        app.send(&admin, "DELETE", &path, json!({})).await;
        app.send(&admin, "DELETE", &path, json!({})).await;
        let entries = audited(&app).await;
        let recipient = format!("recipient {id}");
        let told: Vec<(&str, &str)> = entries
            .iter()
            .map(|(action, target, _)| (action.as_str(), target.as_str()))
            .collect();
        let holds_an_address = entries
            .iter()
            .any(|(_, _, entry)| entry.contains("someone@"));
        assert_eq!(
            (told, holds_an_address),
            (
                vec![
                    ("calendar.weekend_post.mail_settings_updated", " "),
                    ("calendar.weekend_post.recipient_added", recipient.as_str()),
                    (
                        "calendar.weekend_post.recipient_removed",
                        recipient.as_str()
                    ),
                ],
                false
            )
        );
    });
}

const SEND_TO_ME: &str = "/admin/weekend-post/mail/send-to-me";

#[test]
fn send_now_to_me_mails_the_coming_weekends_post_to_the_acting_admin_only() {
    run(async {
        let (app, admin) = app().await;
        mail_weekend(&app, &TWO).await;
        add(&app, &admin, "someone@club.example").await;
        let answer = app.send(&admin, "POST", SEND_TO_ME, json!({})).await;
        let to: Vec<Vec<String>> = app.outbox().into_iter().map(|mail| mail.to).collect();
        assert_eq!(
            (answer.status, answer.body, to),
            (
                200,
                json!({ "result": "sent", "reason": null }),
                vec![vec![ADMIN.to_string()]]
            )
        );
    });
}

fn mailed(app: &TestApp) -> Vec<Vec<String>> {
    app.outbox().into_iter().map(|mail| mail.to).collect()
}

async fn weekly_sendings(app: &TestApp, admin: &Caller) -> Value {
    let path = "/admin/weekend-post/mail/sendings";
    app.get(admin, path).await.body["sendings"].clone()
}

#[test]
fn post_send_with_to_mails_that_address_only_and_not_as_the_weekends_sending() {
    run(async {
        let (app, admin) = app().await;
        mail_weekend(&app, &TWO).await;
        add(&app, &admin, "someone@club.example").await;
        let send = ["post", "send", "--to", "other@club.example"];
        let said = app.command(ADMIN, &send).await;
        assert_eq!(
            (said, mailed(&app), weekly_sendings(&app, &admin).await),
            (
                Ok("other@club.example: sent".to_string()),
                vec![vec!["other@club.example".to_string()]],
                json!([])
            )
        );
    });
}

#[test]
fn post_send_without_to_mails_the_list_and_records_who_got_it() {
    run(async {
        let (app, admin) = app().await;
        mail_weekend(&app, &TWO).await;
        add(&app, &admin, "ann@club.example").await;
        add(&app, &admin, "bo@club.example").await;
        let said = app.command(ADMIN, &["post", "send"]).await;
        // No page reads a send-now yet
        let recorded: (bool, String, bool) = sqlx::query_as(
            "SELECT scheduled, result,
                    reached = ARRAY(SELECT id FROM calendar.post_mail_recipient ORDER BY id)
             FROM calendar.post_sending",
        )
        .fetch_one(app.db())
        .await
        .unwrap();
        assert_eq!(
            (said, mailed(&app), recorded),
            (
                Ok("ann@club.example: sent\nbo@club.example: sent".to_string()),
                vec![vec![
                    "ann@club.example".to_string(),
                    "bo@club.example".to_string()
                ]],
                (false, "sent".to_string(), true)
            )
        );
    });
}

#[test]
fn post_send_to_an_address_that_cannot_be_mailed_fails_and_says_why() {
    run(async {
        let (app, _) = app().await;
        mail_weekend(&app, &TWO).await;
        let said = app
            .command(ADMIN, &["post", "send", "--to", "nonsense"])
            .await;
        let why = "nonsense: not sent, an address of the mail is not well formed";
        assert_eq!(said, Err(why.to_string()));
    });
}

#[test]
fn only_one_who_may_configure_sends_the_post_now() {
    run(async {
        let (app, _) = app().await;
        mail_weekend(&app, &TWO).await;
        let visitor = app.anonymous();
        let bob = app.user("bob@club.example").await;
        for tile in ["calendar", "calendar-sync", "calendar-edit", "weekend-post"] {
            app.grant_to_user(tile, "bob@club.example").await;
        }
        let mut to_everyone = Vec::new();
        for method in ["GET", "POST"] {
            for caller in [&visitor, &bob] {
                let answer = app.send(caller, method, SEND_TO_ALL, json!({})).await;
                to_everyone.push(answer.status);
            }
        }
        assert_eq!(to_everyone, [401, 403, 401, 403]);
        let refused = (
            app.send(&visitor, "POST", SEND_TO_ME, json!({}))
                .await
                .status,
            app.send(&bob, "POST", SEND_TO_ME, json!({})).await.status,
            app.command("bob@club.example", &["post", "send"])
                .await
                .is_err(),
            mailed(&app).len(),
        );
        app.grant_to_user("weekend-post-admin", "bob@club.example")
            .await;
        let send = ["post", "send", "--to", "bob@club.example"];
        let granted = app.command("bob@club.example", &send).await;
        assert_eq!((refused, granted.is_ok()), ((401, 403, true, 0), true));
    });
}

async fn admin_id(app: &TestApp) -> i64 {
    sqlx::query_scalar("SELECT id FROM skali.users WHERE email = $1")
        .bind(ADMIN)
        .fetch_one(app.db())
        .await
        .unwrap()
}

const SEND_TO_ALL: &str = "/admin/weekend-post/mail/send-to-all";

#[test]
fn send_to_everyone_says_the_weekend_and_how_many_then_mails_the_list_and_audits_numbers() {
    run(async {
        let (app, admin) = app().await;
        let saturday = mail_weekend(&app, &TWO).await;
        add(&app, &admin, "ann@club.example").await;
        add(&app, &admin, "bo@club.example").await;
        let mut shown = app.get(&admin, SEND_TO_ALL).await.body;
        let sunday = shown.as_object_mut().unwrap().remove("sunday");
        let press = json!({ "saturday": saturday, "sent_at": null });
        let answer = app.send(&admin, "POST", SEND_TO_ALL, press).await;
        let entry: (String,) = sqlx::query_as(
            "SELECT details::text FROM skali.audit_log
             WHERE action = 'calendar.weekend_post.sent_to_everyone'",
        )
        .fetch_one(app.db())
        .await
        .unwrap();
        assert_eq!(
            (
                shown,
                sunday.is_some(),
                (answer.status, answer.body),
                mailed(&app),
                serde_json::from_str::<Value>(&entry.0).unwrap()
            ),
            (
                json!({
                    "saturday": saturday,
                    "recipients": 2,
                    "home_games": true,
                    "sent_at": null,
                    "under_way": false
                }),
                true,
                (200, json!({ "result": "sent", "reason": null })),
                vec![vec![
                    "ann@club.example".to_string(),
                    "bo@club.example".to_string()
                ]],
                json!({
                    "recipients": 2,
                    "sent": 2,
                    "failed": 0,
                    "again": false,
                    "by": admin_id(&app).await,
                    "names_changed": 0
                })
            )
        );
    });
}
