//! The mail sender a module reaches through its context (ADR 0031).

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use skali_module_api::{Mail, MailError, Mailer, Sent};

/// The sender of a deployment without SMTP settings: nothing is sent.
struct NotConfigured;

impl Mailer for NotConfigured {
    fn send<'a>(&'a self, _mail: Mail) -> Pin<Box<dyn Future<Output = Sent> + Send + 'a>> {
        Box::pin(async { Err(MailError::NotConfigured) })
    }
}

pub(crate) fn not_configured() -> Arc<dyn Mailer> {
    Arc::new(NotConfigured)
}

/// The sender of a test: keeps each mail for the test to read, sends
/// nothing, and answers that every address got it.
#[cfg(feature = "testing")]
#[derive(Default)]
pub(crate) struct Outbox(std::sync::Mutex<Vec<Mail>>);

#[cfg(feature = "testing")]
impl Outbox {
    pub(crate) fn mails(&self) -> Vec<Mail> {
        self.0.lock().expect("the outbox is not poisoned").clone()
    }
}

#[cfg(feature = "testing")]
impl Mailer for Outbox {
    fn send<'a>(&'a self, mail: Mail) -> Pin<Box<dyn Future<Output = Sent> + Send + 'a>> {
        let results = mail.to.iter().map(|to| (to.clone(), Ok(()))).collect();
        self.0
            .lock()
            .expect("the outbox is not poisoned")
            .push(mail);
        Box::pin(async { Ok(results) })
    }
}

#[cfg(test)]
mod tests {
    use std::process::ExitCode;
    use std::sync::Mutex;

    use skali_module_api::{Module, Permission, Rule, Tile};

    use super::*;

    use crate::testdb::TestDb;
    use crate::{run_from, Build};

    /// A module whose tick sends a mail and keeps what the call answered.
    fn mailing(seen: &Arc<Mutex<String>>) -> Module {
        let seen = seen.clone();
        Module::new("notes")
            .tile(Tile::new("notes").available_with("notes.read"))
            .permissions([Permission::new("read", Rule::LoggedIn)])
            .tick(move |ctx| {
                let seen = seen.clone();
                async move {
                    let sent = ctx
                        .mail()
                        .send(Mail {
                            to: vec!["ann@club.example".to_string()],
                            subject: "News".to_string(),
                            text: "Hello".to_string(),
                            attachments: Vec::new(),
                        })
                        .await;
                    *seen.lock().unwrap() = match sent {
                        Ok(results) => format!("{results:?}"),
                        Err(error) => error.to_string(),
                    };
                    Ok(())
                }
            })
    }

    #[test]
    fn without_smtp_skali_starts_and_a_send_says_that_mail_is_not_configured() {
        let seen = Arc::new(Mutex::new(String::new()));
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let db = runtime.block_on(async {
            let db = TestDb::new().await;
            crate::database::migrate_command(Some(&db.url()), &[mailing(&seen)])
                .await
                .unwrap();
            db
        });
        let build = Build {
            variant: "test",
            panel: br#"{"name": "Example Club"}"#,
            panel_file: "/repo/panel-test.json",
        };
        let url = db.url();
        let line = ["skali", "tick", "--database-url", url.as_str()];
        let code = run_from(line, build, vec![mailing(&seen)]);
        // Dropped on a runtime, which dropping the database needs
        runtime.block_on(async { drop(db) });
        assert_eq!(
            (format!("{code:?}"), seen.lock().unwrap().clone()),
            (
                format!("{:?}", ExitCode::SUCCESS),
                "mail is not configured".to_string()
            )
        );
    }
}
