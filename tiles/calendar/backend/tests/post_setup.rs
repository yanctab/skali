//! The setup list of the weekend post: what is still missing before the first
//! post, through skali's real router.

mod common;

use common::app;
use skali_module_api::MailState;
use skali_testing::{json, run};

const SETUP: &str = "/admin/weekend-post/setup";

#[test]
fn only_a_holder_of_post_configure_reads_the_setup() {
    run(async {
        let (app, _) = app().await;
        let bob = app.user("bob@club.example").await;
        let carol = app.user("carol@club.example").await;
        app.grant_to_user("weekend-post-admin", "carol@club.example")
            .await;

        let answers = [
            app.get(&app.anonymous(), SETUP).await.status,
            app.get(&bob, SETUP).await.status,
            app.get(&carol, SETUP).await.status,
        ];

        assert_eq!(answers, [401, 403, 200]);
    });
}

#[test]
fn a_fresh_install_has_mail_as_the_mailer_says_and_nothing_else() {
    run(async {
        let (app, admin) = app().await;

        let answer = app.get(&admin, SETUP).await;

        assert_eq!(
            answer.body,
            json!({
                "mail": "configured",
                "background": false,
                "home_venues": 0,
                "recipients": 0,
            })
        );
    });
}

#[test]
fn each_item_is_done_after_it_is_set() {
    run(async {
        let (app, admin) = app().await;
        let png = include_bytes!("fixtures/background.png").to_vec();
        app.post_file(&admin, "/admin/weekend-post/background", png)
            .await;
        let venues = json!({ "home_venues": ["Sport Hall", "North Hall"] });
        app.send(&admin, "PUT", "/admin/weekend-post/settings", venues)
            .await;
        let recipient = json!({ "address": "post@club.example" });
        app.send(
            &admin,
            "POST",
            "/admin/weekend-post/mail/recipients",
            recipient,
        )
        .await;

        let answer = app.get(&admin, SETUP).await;

        assert_eq!(
            answer.body,
            json!({
                "mail": "configured",
                "background": true,
                "home_venues": 2,
                "recipients": 1,
            })
        );
    });
}

#[test]
fn the_mail_item_is_configured_a_test_inbox_or_missing() {
    run(async {
        let (app, admin) = app().await;

        let mut answers = Vec::new();
        for state in [
            MailState::Configured,
            MailState::TestInbox,
            MailState::NotConfigured,
            MailState::PasswordUnreadable,
        ] {
            app.set_mail_state(state);
            answers.push(app.get(&admin, SETUP).await.body["mail"].clone());
        }

        assert_eq!(
            answers,
            [
                json!("configured"),
                json!("test_inbox"),
                json!("missing"),
                json!("missing"),
            ]
        );
    });
}
