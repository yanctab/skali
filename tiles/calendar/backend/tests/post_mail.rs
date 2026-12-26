//! The settings of the weekly mail of the weekend post and its recipients,
//! through skali's real router.

mod common;

use common::app;
use skali_module_api::serde_json::Value;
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
                [&json!(false), &json!(7), &json!("Hemmamatcher helgen {datum}")],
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
                vec![
                    json!("Someone@club.example"),
                    json!("other@club.example")
                ],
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
