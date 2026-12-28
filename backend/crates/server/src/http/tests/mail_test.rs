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
    set.retain(|(name, _)| !more.iter().any(|(other, _)| other == name));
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

/// What the answer says of a send that failed: why, and the code.
async fn failure(state: &AppState) -> (serde_json::Value, serde_json::Value) {
    let (status, answer) = test_mail(state).await;
    assert_eq!(status, StatusCode::OK);
    (answer["failure"].clone(), answer["code"].clone())
}

fn failed(why: &str) -> (serde_json::Value, serde_json::Value) {
    (why.into(), serde_json::Value::Null)
}

#[tokio::test]
async fn with_no_mail_server_the_test_says_that_none_is_set_up() {
    let db = crate::testdb::TestDb::new().await;
    let state = mail_state(&db, &[]).await;
    assert_eq!(failure(&state).await, failed("not_configured"));
}

#[tokio::test]
async fn a_password_stored_with_another_key_is_said_to_be_unreadable() {
    let db = crate::testdb::TestDb::new().await;
    let mut state = mail_state(&db, &[("SKALI_SECRET_KEY", SECRET_KEY)]).await;
    store_mail(&state).await;
    state.mail.key = None;
    state.mailer = crate::mail::in_force(state.pool.clone(), state.mail.clone());
    assert_eq!(failure(&state).await, failed("password_unreadable"));
}

#[tokio::test]
async fn a_server_that_cannot_be_reached_is_named() {
    let db = crate::testdb::TestDb::new().await;
    let server = FakeSmtp::closing().await;
    let state = sending_to(&db, &server, &[]).await;
    let answer = test_mail(&state).await.1;
    assert_eq!(
        (&answer["failure"], &answer["server"]),
        (
            &serde_json::json!("unreachable"),
            &serde_json::json!(format!("127.0.0.1:{}", server.port))
        )
    );
}

#[tokio::test]
async fn a_refused_address_is_told_with_the_code_and_no_server_text() {
    let db = crate::testdb::TestDb::new().await;
    let server = FakeSmtp::refusing("ann@club.example").await;
    let state = sending_to(&db, &server, &[]).await;
    assert_eq!(
        failure(&state).await,
        (serde_json::json!("refused"), serde_json::json!("550"))
    );
}

#[tokio::test]
async fn a_server_without_the_encryption_asked_for_is_told_as_such() {
    let db = crate::testdb::TestDb::new().await;
    let server = FakeSmtp::accepting().await;
    let state = sending_to(&db, &server, &[("SKALI_SMTP_TLS", "starttls")]).await;
    assert_eq!(failure(&state).await, failed("encryption"));
}

#[tokio::test]
async fn the_test_mail_is_logged_as_skalis_send_is_not_audited_and_gives_no_password_away() {
    let logs = crate::recording::record_logs();
    let db = crate::testdb::TestDb::new().await;
    let server = FakeSmtp::refusing_login().await;
    let login = [
        ("SKALI_SMTP_TLS", "starttls"),
        ("SKALI_SMTP_USER", "panel"),
        ("SKALI_SMTP_PASSWORD", MAIL_PASSWORD),
    ];
    let state = sending_to(&db, &server, &login).await;
    let audited = |state: AppState| async move {
        let cookie = ann_cookie(&state).await;
        let log = json_get(&state, "/api/admin/audit", &cookie).await;
        let entries = log["entries"].as_array().unwrap();
        entries
            .iter()
            .filter(|entry| entry["action"].to_string().contains("mail"))
            .count()
    };
    let answer = test_mail(&state).await.1.to_string();
    let logged = logs.text();
    let line = logged
        .lines()
        .find(|line| line.contains("mail send done"))
        .unwrap_or_default();
    assert_eq!(
        (
            line.contains("\"module\":\"skali\""),
            line.contains("ann@club.example"),
            logged.contains(MAIL_PASSWORD) || answer.contains(MAIL_PASSWORD),
            audited(state).await
        ),
        (true, false, false, 0),
        "{line}"
    );
}
