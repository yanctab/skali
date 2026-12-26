//! The settings of the weekly mail of the weekend post and its recipients,
//! through skali's real router.

mod common;

use common::app;
use skali_module_api::serde_json::Value;
use skali_testing::{json, run};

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
