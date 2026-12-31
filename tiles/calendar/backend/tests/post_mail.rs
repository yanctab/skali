//! The settings of the weekly mail of the weekend post and its recipients,
//! through skali's real router.

mod common;

use common::app;
use skali_module_api::serde_json::Value;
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
        app.set_language("sv").await;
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
                    &json!("Hemmamatcher helgen {date}")
                ],
                200,
                [&json!(true), &json!(5), &json!("Games {datum}")]
            )
        );
    });
}

#[test]
fn the_default_subject_follows_the_language_until_one_is_saved() {
    run(async {
        let (app, admin) = app().await;
        app.send(&admin, "PUT", MAIL, json!({ "enabled": true }))
            .await;
        let english = app.get(&admin, MAIL).await.body["subject_template"].clone();
        app.set_language("sv").await;
        let swedish = app.get(&admin, MAIL).await.body["subject_template"].clone();
        assert_eq!(
            [english, swedish],
            [
                json!("Home games, {date}"),
                json!("Hemmamatcher helgen {date}")
            ]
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
            json!({ "enabled": true, "subject_template": "Games {day}" }),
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

#[test]
fn a_subject_of_more_than_150_characters_is_refused() {
    run(async {
        let (app, admin) = app().await;
        let mut answered = Vec::new();
        // Characters, not bytes: each of these is two bytes
        for length in [150, 151] {
            let change = json!({ "subject_template": "å".repeat(length) });
            let answer = app.send(&admin, "PUT", MAIL, change).await;
            answered.push((answer.status, answer.body["reason"].clone()));
        }

        assert_eq!(
            answered,
            [(200, Value::Null), (400, json!("subject_too_long"))]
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
fn an_address_without_a_dot_in_its_domain_or_over_254_characters_is_refused_in_both_lists() {
    run(async {
        let (app, admin) = app().await;
        // 254 with `@club.example`, and one more
        let longest = format!("{}@club.example", "a".repeat(241));
        let over = format!("a{longest}");
        let mut answers = Vec::new();
        for list in [RECIPIENTS, "/admin/weekend-post/mail/held-recipients"] {
            for address in ["a@b", over.as_str(), longest.as_str()] {
                let answer = app
                    .send(&admin, "POST", list, json!({ "address": address }))
                    .await;
                answers.push((answer.status, answer.body["reason"].clone()));
            }
        }
        let refused = (400, json!("address_invalid"));
        let added = (201, Value::Null);
        assert_eq!(
            answers,
            [
                refused.clone(),
                refused.clone(),
                added.clone(),
                refused.clone(),
                refused,
                added
            ]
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

const HELD: &str = "/admin/weekend-post/mail/held-recipients";

async fn held_addresses(app: &TestApp, admin: &Caller) -> Vec<Value> {
    let body = app.get(admin, MAIL).await.body;
    body["held_recipients"]
        .as_array()
        .expect("the list is read with the mail")
        .iter()
        .map(|recipient| recipient["address"].clone())
        .collect()
}

#[test]
fn an_address_is_added_to_the_held_list_and_removed_apart_from_the_recipients() {
    run(async {
        let (app, admin) = app().await;
        let body = json!({ "address": " eve@club.example " });
        let added = app.send(&admin, "POST", HELD, body).await;
        let listed = (
            held_addresses(&app, &admin).await,
            addresses(&app, &admin).await,
        );
        let path = format!("{HELD}/{}", added.body["id"]);
        let removed = app.send(&admin, "DELETE", &path, json!({})).await.status;
        assert_eq!(
            (
                added.status,
                listed,
                removed,
                held_addresses(&app, &admin).await
            ),
            (201, (vec![json!("eve@club.example")], vec![]), 204, vec![])
        );
    });
}

#[test]
fn the_held_list_refuses_what_the_recipients_refuse() {
    run(async {
        let (app, admin) = app().await;
        let mut answers = Vec::new();
        // The same address may be a recipient too
        add(&app, &admin, "address0@club.example").await;
        for number in 0..51 {
            let body = json!({ "address": format!("address{number}@club.example") });
            answers.push(app.send(&admin, "POST", HELD, body).await);
        }
        for address in ["ADDRESS1@club.example", "not an address"] {
            let body = json!({ "address": address });
            answers.push(app.send(&admin, "POST", HELD, body).await);
        }
        let said: Vec<_> = [0, 50, 51, 52]
            .map(|at| (answers[at].status, answers[at].body["reason"].clone()))
            .into();
        let unknown = format!("{HELD}/999999");
        let gone = app.send(&admin, "DELETE", &unknown, json!({})).await.status;
        assert_eq!(
            (said, gone),
            (
                vec![
                    (201, Value::Null),
                    (409, json!("recipients_full")),
                    (409, json!("recipient_taken")),
                    (400, json!("address_invalid")),
                ],
                404
            )
        );
    });
}

#[test]
fn only_those_who_configure_the_post_change_the_held_list() {
    run(async {
        let (app, _) = app().await;
        let bob = app.user("bob@club.example").await;
        app.grant_to_user("weekend-post", "bob@club.example").await;
        let body = json!({ "address": "eve@club.example" });
        let refused = app.send(&bob, "POST", HELD, body.clone()).await.status;
        let remove = format!("{HELD}/1");
        let kept = app.send(&bob, "DELETE", &remove, json!({})).await.status;
        app.grant_to_user("weekend-post-admin", "bob@club.example")
            .await;
        let allowed = app.send(&bob, "POST", HELD, body).await.status;
        assert_eq!((refused, kept, allowed), (403, 403, 201));
    });
}

#[test]
fn the_audit_log_never_names_an_address_of_the_held_list() {
    run(async {
        let (app, admin) = app().await;
        let body = json!({ "address": "eve@club.example" });
        let added = app.send(&admin, "POST", HELD, body).await;
        let path = format!("{HELD}/{}", added.body["id"]);
        app.send(&admin, "DELETE", &path, json!({})).await;
        let entries = audited(&app).await;
        let said: Vec<_> = entries
            .iter()
            .map(|(action, _, entry)| (action.as_str(), entry.contains("eve@")))
            .collect();
        assert_eq!(
            said,
            [
                ("calendar.weekend_post.held_recipient_added", false),
                ("calendar.weekend_post.held_recipient_removed", false),
            ]
        );
    });
}
