//! The test mail an admin sends from the General page (ADR 0033 §5).

use super::*;
use crate::fake_smtp::FakeSmtp;

const PATH: &str = "/api/admin/mail/test";

/// An admin's skali whose deployment sends to this server, unencrypted and
/// with these further variables.
async fn sending_to(
    db: &crate::testdb::TestDb,
    server: &FakeSmtp,
    more: &[(&str, &str)],
) -> AppState {
    let port = server.port.to_string();
    let mut set = vec![
        ("SKALI_SMTP_HOST", "127.0.0.1"),
        ("SKALI_SMTP_PORT", port.as_str()),
        ("SKALI_SMTP_TLS", "none"),
        ("SKALI_SMTP_FROM", "panel@club.example"),
    ];
    set.extend_from_slice(more);
    mail_state(db, &set).await
}

/// What the admin Ann is answered when she sends the test mail.
async fn test_mail(state: &AppState) -> (StatusCode, serde_json::Value) {
    let cookie = ann_cookie(state).await;
    send_json(state, "POST", PATH, &cookie, serde_json::Value::Null).await
}

#[tokio::test]
async fn the_test_mail_goes_to_the_admin_who_asks_and_the_answer_says_so() {
    let db = crate::testdb::TestDb::new().await;
    let server = FakeSmtp::accepting().await;
    let state = sending_to(&db, &server, &[]).await;
    let answer = test_mail(&state).await;
    let mails = server.mails();
    assert_eq!(
        (
            answer,
            mails[0].recipients.clone(),
            mails[0].data.contains("Subject: Test mail from skali")
        ),
        (
            (
                StatusCode::OK,
                serde_json::json!({
                    "failure": null,
                    "code": null,
                    "to": "ann@club.example",
                    "server": format!("127.0.0.1:{}", server.port),
                    "test_inbox": false,
                })
            ),
            vec!["ann@club.example".to_string()],
            true
        )
    );
}

#[tokio::test]
async fn with_a_test_inbox_the_answer_says_that_the_mail_went_there() {
    let db = crate::testdb::TestDb::new().await;
    let server = FakeSmtp::accepting().await;
    let state = sending_to(&db, &server, &[("SKALI_SMTP_TEST_INBOX", "true")]).await;
    let answer = test_mail(&state).await.1;
    assert_eq!(
        (&answer["failure"], &answer["test_inbox"]),
        (&serde_json::Value::Null, &serde_json::json!(true))
    );
}

#[tokio::test]
async fn only_an_admin_sends_the_test_mail() {
    let db = crate::testdb::TestDb::new().await;
    let server = FakeSmtp::accepting().await;
    let state = sending_to(&db, &server, &[]).await;
    let bob = cookie_of(&state, "bob@club.example").await;
    let other = send_json(&state, "POST", PATH, &bob, serde_json::Value::Null).await;
    let anonymous = send_json(&state, "POST", PATH, "", serde_json::Value::Null).await;
    assert_eq!(
        (other.0, anonymous.0, server.connections()),
        (StatusCode::FORBIDDEN, StatusCode::UNAUTHORIZED, 0)
    );
}
