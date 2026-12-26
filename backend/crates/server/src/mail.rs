//! The mail sender a module reaches through its context (ADR 0031).

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use skali_module_api::{Mail, MailError, Mailer, Sent};

/// A sender that sends nothing and says why.
struct Refusing(MailError);

impl Mailer for Refusing {
    fn send<'a>(&'a self, _mail: Mail) -> Pin<Box<dyn Future<Output = Sent> + Send + 'a>> {
        Box::pin(async { Err(self.0.clone()) })
    }
}

/// The sender of a deployment without SMTP settings.
pub(crate) fn not_configured() -> Arc<dyn Mailer> {
    Arc::new(Refusing(MailError::NotConfigured))
}

/// The sender in the context of an MCP tool (ADR 0031 §2).
pub(crate) fn refused_to_tools() -> Arc<dyn Mailer> {
    Arc::new(Refusing(MailError::NotAvailableToTools))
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

    use skali_module_api::{Module, Permission, Rule, Tile, Tool};

    use super::*;

    use crate::config::{Config, Environment};
    use crate::http::AppState;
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

    #[tokio::test]
    async fn a_tool_run_from_the_command_line_may_not_send_mail_either() {
        let tool = Tool::new(
            "send_news",
            "Sends the news",
            serde_json::json!({ "type": "object" }),
            "tell",
            |ctx, _| async move {
                let sent = ctx
                    .mail()
                    .send(Mail {
                        to: vec!["ann@club.example".to_string()],
                        subject: "News".to_string(),
                        text: "Hello".to_string(),
                        attachments: Vec::new(),
                    })
                    .await;
                sent.map(|_| serde_json::Value::Null)
                    .map_err(|error| error.to_string())
            },
        );
        let modules = vec![Module::new("notes")
            .tile(Tile::new("notes").available_with("notes.tell"))
            .permissions([Permission::new("tell", Rule::Public)])
            .tools([tool])];
        let db = TestDb::new().await;
        crate::database::migrate_command(Some(&db.url()), &modules)
            .await
            .unwrap();
        let pool = db.pool().await;
        crate::auth::store::record_tiles_seen(&pool, &modules)
            .await
            .unwrap();
        let grant = crate::auth::access::Grant::Public;
        assert!(crate::auth::store::add_grant(&pool, "notes", &grant)
            .await
            .unwrap());
        let state = AppState {
            layout: Arc::new(crate::PanelLayout::of_all(&modules)),
            modules: Arc::new(modules),
            pool,
            config: Config {
                public_url: String::new(),
                environment: Environment::Production,
                client_ip_header: None,
            },
            mailer: not_configured(),
        };
        let called = crate::mcp::call(&state, None, "send_news", "{}").await;
        assert_eq!(
            called,
            Err("mail is not available to MCP tools".to_string())
        );
    }
}
