//! The test mail, which says whether the mail settings work: `skali mail test`
//! (ADR 0031 §4) and the General page's button (ADR 0033 §5).

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::Serialize;
use skali_module_api::{well_formed_address, Mail, MailError, PLATFORM_ID};

use crate::auth::Principal;
use crate::http::{ApiError, AppState};
use crate::mail::{cause, Cause};
use crate::mail_settings::{self, InForce};

/// `skali mail test --to <to> --as <acting>`: sends the test mail and says
/// what happened.
pub(crate) async fn test(state: &AppState, acting: &str, to: &str) -> Result<String, String> {
    require_active_admin(state, acting).await?;
    // The sender is called without a context, which is what checks a
    // module's addresses
    if !well_formed_address(to) {
        return Err("the address given with --to is not a well formed address".to_string());
    }
    let Err(error) = send_test_mail(state, to).await else {
        return Ok("The test mail was sent.".to_string());
    };
    let mut said = format!("the test mail was not sent: {error}");
    if cause(&error) == Cause::Login && user_has_no_at(state).await {
        said.push_str("\nMany mail services want the whole email address as the user.");
    }
    Err(said)
}

/// Whether the settings in force sign in as a user that is no whole address.
async fn user_has_no_at(state: &AppState) -> bool {
    let Ok(InForce::Settings(smtp)) = mail_settings::in_force(&state.pool, &state.mail).await
    else {
        return false;
    };
    smtp.security
        .login()
        .is_some_and(|login| !login.user.contains('@'))
}

/// Sends the test mail to this address by the settings in force.
async fn send_test_mail(state: &AppState, to: &str) -> Result<(), MailError> {
    // Logged as a module's send is, under skali's own name (ADR 0031 §3)
    let mailer = crate::mail::logged(state.mailer.clone(), PLATFORM_ID);
    let sent = mailer.send(test_mail(to)).await;
    sent.and_then(|results| results.into_iter().try_for_each(|(_, result)| result))
}

/// What became of the test mail an admin asked for.
#[derive(Serialize)]
struct TestResult {
    /// Why it was not sent; null when it was.
    failure: Option<&'static str>,
    /// The three digits of a refusal.
    code: Option<String>,
    /// The admin's own address.
    to: String,
    /// The server in force, as `host:port`.
    server: Option<String>,
    test_inbox: bool,
}

/// `POST /api/admin/mail/test`: sends the test mail to the admin who asks.
pub(crate) async fn send_to_me(State(state): State<AppState>, principal: Principal) -> Response {
    let Principal::User(admin) = principal else {
        return ApiError::login_required().into_response();
    };
    let in_force = match mail_settings::in_force(&state.pool, &state.mail).await {
        Ok(in_force) => in_force,
        Err(error) => {
            tracing::error!(%error, "could not send the test mail");
            return StatusCode::INTERNAL_SERVER_ERROR.into_response();
        }
    };
    let (server, test_inbox) = match &in_force {
        InForce::Settings(smtp) => (
            Some(format!("{}:{}", smtp.host, smtp.port)),
            smtp.test_inbox,
        ),
        _ => (None, false),
    };
    let sent = send_test_mail(&state, &admin.email).await;
    let (failure, code) = match &sent {
        Ok(()) => (None, None),
        Err(MailError::NotConfigured) => match in_force {
            InForce::PasswordUnreadable(_) => (Some("password_unreadable"), None),
            _ => (Some("not_configured"), None),
        },
        Err(error) => match cause(error) {
            Cause::TimedOut => (Some("timed_out"), None),
            Cause::Unreachable => (Some("unreachable"), None),
            Cause::Encryption => (Some("encryption"), None),
            Cause::Login => (Some("login"), None),
            Cause::Refused(code) => (Some("refused"), Some(code)),
            Cause::NotMade | Cause::Other => (Some("not_sent"), None),
        },
    };
    Json(TestResult {
        failure,
        code,
        to: admin.email,
        server,
        test_inbox,
    })
    .into_response()
}

fn test_mail(to: &str) -> Mail {
    Mail {
        to: vec![to.to_string()],
        subject: "Test mail from skali".to_string(),
        text: "This is a test mail from skali. If you can read it, sending mail works.\n"
            .to_string(),
        attachments: Vec::new(),
    }
}

/// [`crate::require_admin`], with a refusal that holds no address: what it
/// says goes to the log.
async fn require_active_admin(state: &AppState, acting: &str) -> Result<(), String> {
    let not_an_admin = format!("{acting} is not an admin");
    match crate::require_admin(&state.pool, acting).await {
        Ok(_) => Ok(()),
        Err(error) if error == not_an_admin => {
            Err("the account given with --as is not an active admin".to_string())
        }
        Err(error) => Err(error),
    }
}

#[cfg(test)]
mod tests {
    use std::future::Future;
    use std::pin::Pin;
    use std::process::ExitCode;
    use std::sync::{Arc, Mutex};

    use skali_module_api::{Mailer, SenderRead, Sent, SentEach, StateRead};

    use super::*;
    use crate::auth::store;
    use crate::config::{Config, Environment};
    use crate::testdb::TestDb;
    use crate::{run_from, Build, PanelLayout};

    /// The mail boundary of a test: keeps each mail and answers that every
    /// address got it.
    #[derive(Default)]
    struct Recording(Mutex<Vec<Mail>>);

    impl Mailer for Recording {
        fn state(&self) -> StateRead<'_> {
            unreachable!("the test mail does not read the state")
        }

        fn sender(&self) -> SenderRead<'_> {
            unreachable!("the test mail does not read the sender")
        }

        fn send_each(&self, _mails: Vec<Mail>, _reply_to: Option<String>) -> SentEach<'_> {
            unreachable!("the test mail is one mail")
        }

        fn send<'a>(&'a self, mail: Mail) -> Pin<Box<dyn Future<Output = Sent> + Send + 'a>> {
            Box::pin(async move {
                let results = mail.to.iter().map(|to| (to.clone(), Ok(()))).collect();
                self.0.lock().unwrap().push(mail);
                Ok(results)
            })
        }
    }

    /// A mail boundary on which nothing gets through, as `0` says.
    struct Failing(Sent);

    impl Mailer for Failing {
        fn state(&self) -> StateRead<'_> {
            unreachable!("the test mail does not read the state")
        }

        fn sender(&self) -> SenderRead<'_> {
            unreachable!("the test mail does not read the sender")
        }

        fn send_each(&self, _mails: Vec<Mail>, _reply_to: Option<String>) -> SentEach<'_> {
            unreachable!("the test mail is one mail")
        }

        fn send<'a>(&'a self, _mail: Mail) -> Pin<Box<dyn Future<Output = Sent> + Send + 'a>> {
            Box::pin(async { self.0.clone() })
        }
    }

    /// What is logged, for a test to read.
    #[derive(Clone, Default)]
    struct Logged(Arc<Mutex<Vec<u8>>>);

    impl Logged {
        fn text(&self) -> String {
            String::from_utf8(self.0.lock().unwrap().clone()).unwrap()
        }
    }

    impl std::io::Write for Logged {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(bytes);
            Ok(bytes.len())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    const ANN: &str = "ann@club.example";
    const TO: &str = "dee@club.example";

    /// A deployment with the admin ann, the user bo, who is none, and the
    /// disabled admin cy.
    async fn deployment(mailer: Arc<dyn Mailer>) -> (TestDb, AppState) {
        let db = TestDb::new().await;
        crate::database::migrate_command(Some(&db.url()), &[])
            .await
            .unwrap();
        let pool = db.pool().await;
        for name in ["ann", "bo", "cy"] {
            let email = format!("{name}@club.example");
            let user = store::create_or_get_user(&pool, &email, None)
                .await
                .unwrap();
            if name != "bo" {
                store::set_admin(&pool, user).await.unwrap();
            }
            if name == "cy" {
                store::set_status(&pool, user, store::Status::Disabled)
                    .await
                    .unwrap();
            }
        }
        let state = AppState {
            modules: Arc::new(Vec::new()),
            layout: Arc::new(PanelLayout::of_all(&[])),
            pool,
            config: Config {
                public_url: String::new(),
                environment: Environment::Production,
                client_ip_header: None,
            },
            mailer,
            mail: Default::default(),
        };
        (db, state)
    }

    #[tokio::test]
    async fn an_acting_account_that_is_no_active_admin_is_refused_and_nothing_is_sent() {
        let outbox = Arc::new(Recording::default());
        let (_db, state) = deployment(outbox.clone()).await;
        let mut refused = Vec::new();
        for acting in ["nobody@club.example", "bo@club.example", "cy@club.example"] {
            refused.push(test(&state, acting, "dee@club.example").await);
        }
        let not_an_admin = Err("the account given with --as is not an active admin".to_string());
        assert_eq!(
            (refused, outbox.0.lock().unwrap().len()),
            (vec![not_an_admin; 3], 0)
        );
    }

    #[tokio::test]
    async fn an_admin_sends_one_test_mail_to_the_address_and_is_told_so() {
        let outbox = Arc::new(Recording::default());
        let (_db, state) = deployment(outbox.clone()).await;
        let said = test(&state, ANN, TO).await;
        let sent = Mail {
            to: vec![TO.to_string()],
            subject: "Test mail from skali".to_string(),
            text: "This is a test mail from skali. If you can read it, sending mail works.\n"
                .to_string(),
            attachments: Vec::new(),
        };
        assert_eq!(
            (said, outbox.0.lock().unwrap().clone()),
            (Ok("The test mail was sent.".to_string()), vec![sent])
        );
    }

    #[tokio::test]
    async fn a_send_that_fails_says_why() {
        let nothing_sent = Err(MailError::NotConfigured);
        let refused = MailError::NotAvailableToTools;
        let address_failed = Ok(vec![(TO.to_string(), Err(refused))]);
        let mut said = Vec::new();
        for sent in [nothing_sent, address_failed] {
            let (_db, state) = deployment(Arc::new(Failing(sent))).await;
            said.push(test(&state, ANN, TO).await);
        }
        assert_eq!(
            said,
            [
                Err("the test mail was not sent: mail is not configured".to_string()),
                Err("the test mail was not sent: mail is not available to MCP tools".to_string()),
            ]
        );
    }

    #[tokio::test]
    async fn a_refused_login_of_a_user_with_no_at_says_that_the_whole_address_is_often_wanted() {
        let refused = "the mail server did not accept the login: 535";
        let mut said = Vec::new();
        for user in ["panel", "panel@club.example"] {
            let failing = Failing(Err(MailError::Failed(refused.to_string())));
            let (_db, mut state) = deployment(Arc::new(failing)).await;
            state.mail = mail_settings::Deployment::read(|variable| match variable {
                "SKALI_SMTP_HOST" => Some("smtp.club.example".to_string()),
                "SKALI_SMTP_FROM" => Some("panel@club.example".to_string()),
                "SKALI_SMTP_USER" => Some(user.to_string()),
                "SKALI_SMTP_PASSWORD" => Some("secret".to_string()),
                _ => None,
            })
            .unwrap();
            said.push(test(&state, ANN, TO).await);
        }
        assert_eq!(
            said,
            [
                Err(format!(
                    "the test mail was not sent: {refused}\nMany mail services want the whole \
                     email address as the user."
                )),
                Err(format!("the test mail was not sent: {refused}")),
            ]
        );
    }

    #[tokio::test]
    async fn an_address_that_is_not_well_formed_is_refused_and_nothing_is_sent() {
        let outbox = Arc::new(Recording::default());
        let (_db, state) = deployment(outbox.clone()).await;
        let said = test(&state, ANN, "Dee <dee@club.example>").await;
        assert_eq!(
            (said, outbox.0.lock().unwrap().len()),
            (
                Err("the address given with --to is not a well formed address".to_string()),
                0
            )
        );
    }

    #[tokio::test]
    async fn a_send_is_logged_once_as_skalis_own_with_no_address() {
        let mut lines = Vec::new();
        let failing: Arc<dyn Mailer> = Arc::new(Failing(Err(MailError::NotConfigured)));
        for mailer in [Arc::new(Recording::default()) as Arc<dyn Mailer>, failing] {
            let (_db, state) = deployment(mailer).await;
            let logged = Logged::default();
            let writer = logged.clone();
            let subscriber = tracing_subscriber::fmt()
                .with_ansi(false)
                .without_time()
                .with_max_level(tracing::Level::INFO)
                .with_writer(move || writer.clone())
                .finish();
            let guard = tracing::subscriber::set_default(subscriber);
            let _ = test(&state, ANN, TO).await;
            drop(guard);
            let text = logged.text();
            assert!(!text.contains('@'), "{text}");
            lines.extend(
                text.lines()
                    .filter(|line| line.contains("mail"))
                    .map(|line| line.trim_start().to_string()),
            );
        }
        assert_eq!(
            lines,
            [
                "INFO skali_server::mail: mail send done module=skali recipients=1 failed=0",
                "WARN skali_server::mail: mail send done module=skali recipients=1 failed=1 \
                 reasons=mail is not configured",
            ]
        );
    }

    #[test]
    fn the_help_names_every_mail_setting() {
        let mut command = <crate::Cli as clap::CommandFactory>::command();
        let test = command
            .find_subcommand_mut("mail")
            .and_then(|mail| mail.find_subcommand_mut("test"))
            .unwrap();
        let help = test.render_long_help().to_string();
        for name in [
            "HOST",
            "PORT",
            "TLS",
            "USER",
            "PASSWORD",
            "FROM",
            "FROM_NAME",
        ] {
            assert!(
                help.contains(&format!("SKALI_SMTP_{name} ")),
                "{name}: {help}"
            );
        }
    }

    #[test]
    fn a_failed_send_exits_non_zero() {
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let db = runtime
            .block_on(deployment(Arc::new(Recording::default())))
            .0;
        let build = Build {
            variant: "test",
            panel: br#"{"name": "Example Club"}"#,
            panel_file: "/repo/panel-test.json",
        };
        let url = db.url();
        // No mail settings, so the deployment's own sender refuses
        let line = [
            "skali",
            "mail",
            "test",
            "--to",
            TO,
            "--as",
            ANN,
            "--database-url",
            url.as_str(),
        ];
        let code = run_from(line, |_| None, build, Vec::new());
        assert_eq!(format!("{code:?}"), format!("{:?}", ExitCode::FAILURE));
        // Dropped on a runtime, which dropping the database needs
        runtime.block_on(async { drop(db) });
    }

    #[test]
    fn the_test_mail_without_an_acting_admin_fails() {
        let build = Build {
            variant: "test",
            panel: br#"{"name": "Example Club"}"#,
            panel_file: "/repo/panel-test.json",
        };
        let line = ["skali", "mail", "test", "--to", "dee@club.example"];
        let code = run_from(line, |_| None, build, Vec::new());
        assert_eq!(format!("{code:?}"), format!("{:?}", ExitCode::FAILURE));
    }
}
