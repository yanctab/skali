//! The mail sender a module reaches through its context (ADR 0031).

use std::error::Error as _;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use lettre::message::header::ContentType;
use lettre::message::{Attachment, Mailbox, MultiPart, SinglePart};
use lettre::transport::smtp::authentication::{Credentials, Mechanism};
#[cfg(test)]
use lettre::transport::smtp::client::Certificate;
use lettre::transport::smtp::client::{AsyncSmtpConnection, TlsParameters};
use lettre::transport::smtp::extension::ClientId;
use lettre::Message;
use skali_module_api::{
    Mail, MailError, MailState, Mailer, Sender, SenderRead, Sent, SentEach, StateRead,
};
use sqlx::PgPool;
use tokio::time::{timeout_at, Instant};

use crate::config::{Security, Smtp};
use crate::mail_settings::{self, Deployment};
use crate::secret_key::Unreadable;

/// A sender that sends nothing and says why.
struct Refusing(MailError);

impl Mailer for Refusing {
    fn send<'a>(&'a self, _mail: Mail) -> Pin<Box<dyn Future<Output = Sent> + Send + 'a>> {
        Box::pin(async { Err(self.0.clone()) })
    }

    fn send_each(&self, _mails: Vec<Mail>, _reply_to: Option<String>) -> SentEach<'_> {
        Box::pin(async { Err(self.0.clone()) })
    }

    fn state(&self) -> StateRead<'_> {
        Box::pin(async {
            match &self.0 {
                MailError::NotConfigured => Ok(MailState::NotConfigured),
                refused => Err(refused.clone()),
            }
        })
    }

    fn sender(&self) -> SenderRead<'_> {
        Box::pin(async {
            match &self.0 {
                MailError::NotConfigured => Ok(None),
                refused => Err(refused.clone()),
            }
        })
    }
}

/// The sender of a stored password that cannot be read: mail is not set up
/// (ADR 0033 §2), and each send says why in the log.
struct PasswordUnreadable(Unreadable);

impl Mailer for PasswordUnreadable {
    fn send_each(&self, _mails: Vec<Mail>, _reply_to: Option<String>) -> SentEach<'_> {
        Box::pin(async {
            let why = self.0;
            tracing::error!(
                ?why,
                "no mail can be sent: the stored password cannot be read"
            );
            Err(MailError::NotConfigured)
        })
    }

    fn send<'a>(&'a self, _mail: Mail) -> Pin<Box<dyn Future<Output = Sent> + Send + 'a>> {
        Box::pin(async {
            let why = self.0;
            tracing::error!(
                ?why,
                "no mail can be sent: the stored password cannot be read"
            );
            Err(MailError::NotConfigured)
        })
    }

    fn state(&self) -> StateRead<'_> {
        Box::pin(async { Ok(MailState::PasswordUnreadable) })
    }

    fn sender(&self) -> SenderRead<'_> {
        Box::pin(async { Ok(None) })
    }
}

/// The sender of a stored user whose password was cleared: mail is not set up.
struct NoPassword;

impl Mailer for NoPassword {
    fn send_each(&self, _mails: Vec<Mail>, _reply_to: Option<String>) -> SentEach<'_> {
        Box::pin(async {
            tracing::error!("no mail can be sent: the stored mail user has no password");
            Err(MailError::NotConfigured)
        })
    }

    fn send<'a>(&'a self, _mail: Mail) -> Pin<Box<dyn Future<Output = Sent> + Send + 'a>> {
        Box::pin(async {
            tracing::error!("no mail can be sent: the stored mail user has no password");
            Err(MailError::NotConfigured)
        })
    }

    fn state(&self) -> StateRead<'_> {
        Box::pin(async { Ok(MailState::NotConfigured) })
    }

    fn sender(&self) -> SenderRead<'_> {
        Box::pin(async { Ok(None) })
    }
}

/// The sender of a deployment without SMTP settings.
pub(crate) fn not_configured() -> Arc<dyn Mailer> {
    Arc::new(Refusing(MailError::NotConfigured))
}

/// `mailer` for one module's context: it logs one line for each call, with
/// the module and the counts. No address is logged (ADR 0031 §3).
pub(crate) fn logged(mailer: Arc<dyn Mailer>, module: &str) -> Arc<dyn Mailer> {
    Arc::new(Logging {
        mailer,
        module: module.to_string(),
    })
}

struct Logging {
    mailer: Arc<dyn Mailer>,
    module: String,
}

impl Mailer for Logging {
    fn state(&self) -> StateRead<'_> {
        self.mailer.state()
    }

    fn sender(&self) -> SenderRead<'_> {
        self.mailer.sender()
    }

    fn send<'a>(&'a self, mail: Mail) -> Pin<Box<dyn Future<Output = Sent> + Send + 'a>> {
        Box::pin(async move {
            let recipients = mail.to.len();
            let sent = self.mailer.send(mail).await;
            let errors: Vec<&MailError> = match &sent {
                Ok(results) => results
                    .iter()
                    .filter_map(|(_, result)| result.as_ref().err())
                    .collect(),
                Err(error) => vec![error; recipients],
            };
            self.log(recipients, &errors);
            sent
        })
    }

    fn send_each(&self, mails: Vec<Mail>, reply_to: Option<String>) -> SentEach<'_> {
        Box::pin(async move {
            let recipients = mails.len();
            let sent = self.mailer.send_each(mails, reply_to).await;
            let errors: Vec<&MailError> = match &sent {
                Ok(results) => results
                    .iter()
                    .filter_map(|result| result.as_ref().err())
                    .collect(),
                Err(error) => vec![error; recipients],
            };
            self.log(recipients, &errors);
            sent
        })
    }
}

impl Logging {
    /// The line of one call: the counts, and why where a mail failed.
    fn log(&self, recipients: usize, errors: &[&MailError]) {
        let failed = errors.len();
        if failed == 0 {
            tracing::info!(module = %self.module, recipients, failed, "mail send done");
            return;
        }
        let mut reasons: Vec<String> = Vec::new();
        for error in errors {
            let why = reason(error);
            if !reasons.contains(&why) {
                reasons.push(why);
            }
        }
        let reasons = reasons.join(", ");
        tracing::warn!(module = %self.module, recipients, failed, %reasons, "mail send done");
    }
}

/// Why a mail failed, told apart by the text of [`MailError::Failed`].
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Cause {
    TimedOut,
    Unreachable,
    /// No encrypted connection could be made as the settings ask.
    Encryption,
    /// The server did not accept the user or the password.
    Login,
    /// With the three digits of the server's answer.
    Refused(String),
    NotMade,
    Other,
}

pub(crate) fn cause(error: &MailError) -> Cause {
    let MailError::Failed(text) = error else {
        return Cause::Other;
    };
    let code = text
        .strip_prefix(REFUSED)
        .and_then(|rest| rest.strip_suffix(')'))
        .filter(|code| code.len() == 3 && code.bytes().all(|b| b.is_ascii_digit()));
    let begins = |prefix: &str| text.starts_with(prefix);
    match code {
        Some(code) => Cause::Refused(code.to_string()),
        None if begins(TIMED_OUT) => Cause::TimedOut,
        None if begins(CANNOT_CONNECT) => Cause::Unreachable,
        None if begins(CANNOT_ENCRYPT) => Cause::Encryption,
        None if begins(NO_LOGIN) => Cause::Login,
        None if begins(NOT_MADE) => Cause::NotMade,
        None => Cause::Other,
    }
}

/// [`cause`] as the log says it: short, and with nothing of the server's own
/// text, which may hold an address.
fn reason(error: &MailError) -> String {
    let why = match error {
        MailError::Failed(_) => match cause(error) {
            Cause::Refused(code) => return format!("refused ({code})"),
            Cause::TimedOut => "timed out",
            Cause::Unreachable => "cannot connect",
            Cause::Encryption => "cannot encrypt",
            Cause::Login => "login not accepted",
            Cause::NotMade => "could not be made",
            Cause::Other => "not sent",
        },
        MailError::NotConfigured => "mail is not configured",
        MailError::NotAvailableToTools => "not available to MCP tools",
        _ => "not a valid mail",
    };
    why.to_string()
}

/// The beginnings of the texts of [`MailError::Failed`] that [`cause`] tells apart.
const TIMED_OUT: &str = "the mail server did not answer in";
const CANNOT_CONNECT: &str = "cannot connect to the mail server";
const CANNOT_ENCRYPT: &str = "cannot make an encrypted connection to the mail server";
const NO_LOGIN: &str = "the mail server did not accept the login";
const REFUSED: &str = "the mail server refused the mail (";
const NOT_MADE: &str = "the mail could not be made";

/// The sender of a deployment with these settings.
pub(crate) fn sender(settings: Option<Smtp>) -> Arc<dyn Mailer> {
    match settings {
        Some(settings) => Arc::new(SmtpMailer {
            settings,
            #[cfg(test)]
            root: None,
        }),
        None => not_configured(),
    }
}

/// The sender of a running skali. It reads the settings at each send, so
/// that a change holds at once (ADR 0033 §4).
pub(crate) fn in_force(pool: PgPool, deployment: Deployment) -> Arc<dyn Mailer> {
    Arc::new(InForce { pool, deployment })
}

struct InForce {
    pool: PgPool,
    deployment: Deployment,
}

impl InForce {
    /// The sender of the settings in force now.
    async fn now(&self) -> Result<Arc<dyn Mailer>, MailError> {
        let settings = mail_settings::in_force(&self.pool, &self.deployment)
            .await
            .map_err(|why| {
                tracing::error!(error = %why, "no mail can be sent");
                MailError::Failed(why)
            })?;
        Ok(match settings {
            mail_settings::InForce::Settings(settings) => sender(Some(settings)),
            mail_settings::InForce::Nothing => not_configured(),
            mail_settings::InForce::NoPassword => Arc::new(NoPassword),
            mail_settings::InForce::PasswordUnreadable(why) => Arc::new(PasswordUnreadable(why)),
        })
    }
}

impl Mailer for InForce {
    fn send<'a>(&'a self, mail: Mail) -> Pin<Box<dyn Future<Output = Sent> + Send + 'a>> {
        Box::pin(async move { self.now().await?.send(mail).await })
    }

    fn send_each(&self, mails: Vec<Mail>, reply_to: Option<String>) -> SentEach<'_> {
        Box::pin(async move { self.now().await?.send_each(mails, reply_to).await })
    }

    fn state(&self) -> StateRead<'_> {
        Box::pin(async move { self.now().await?.state().await })
    }

    fn sender(&self) -> SenderRead<'_> {
        Box::pin(async move { self.now().await?.sender().await })
    }
}

/// The longest one mail may take (ADR 0031 §3).
const MOST_PER_MAIL: Duration = Duration::from_secs(30);
/// The longest skali waits for the goodbye of a server that has the mail.
const MOST_FOR_GOODBYE: Duration = Duration::from_secs(2);

/// Why one mail did not get to the server.
enum Failure {
    /// This address only: the call goes on.
    Address(MailError),
    /// The server: the rest of the call fails with this, untried.
    Server(MailError),
}

/// Sends through an SMTP server, one mail to each address.
struct SmtpMailer {
    settings: Smtp,
    /// The certificate of a test's server, trusted besides the usual ones.
    #[cfg(test)]
    root: Option<Vec<u8>>,
}

impl SmtpMailer {
    /// A Message-ID of skali's own, at the domain of the sender's address:
    /// without one, some servers take a mail for spam.
    fn message_id(&self) -> String {
        let (_, domain) = self
            .settings
            .from
            .rsplit_once('@')
            .unwrap_or(("", "localhost"));
        let random = &crate::auth::links::new_secret()[..32];
        format!("<{random}@{domain}>")
    }

    /// The mail as it is sent to one address. The answers go to `reply_to`,
    /// else to the sender.
    fn message(&self, mail: &Mail, to: &str, reply_to: Option<&str>) -> Result<Message, MailError> {
        let address = |text: &str| text.parse().map_err(|_| MailError::InvalidAddress);
        let sender = Mailbox::new(
            self.settings.from_name.clone(),
            address(&self.settings.from)?,
        );
        let builder = Message::builder()
            .message_id(Some(self.message_id()))
            .from(sender.clone())
            .reply_to(match reply_to {
                Some(reply_to) => Mailbox::new(None, address(reply_to)?),
                None => sender,
            })
            .to(Mailbox::new(None, address(to)?))
            .subject(mail.subject.clone());
        let text = SinglePart::plain(mail.text.clone());
        if mail.attachments.is_empty() {
            builder.singlepart(text)
        } else {
            let mut parts = MultiPart::mixed().singlepart(text);
            for file in &mail.attachments {
                let content_type = ContentType::parse(&file.content_type)
                    .map_err(|_| MailError::InvalidAttachment)?;
                parts = parts.singlepart(
                    Attachment::new(file.name.clone()).body(file.bytes.clone(), content_type),
                );
            }
            builder.multipart(parts)
        }
        .map_err(|error| MailError::Failed(format!("{NOT_MADE}: {error}")))
    }

    /// Sends the messages in their order, and gives a result for each. Once
    /// the server has failed, the rest fails with the same, untried.
    async fn deliver_all(&self, messages: &[Message]) -> Vec<Result<(), MailError>> {
        let mut results = Vec::new();
        let mut server_failed = None;
        for message in messages {
            let result = match &server_failed {
                Some(error) => Err(MailError::clone(error)),
                None => match self.deliver(message).await {
                    Ok(()) => Ok(()),
                    Err(Failure::Address(error)) => Err(error),
                    Err(Failure::Server(error)) => {
                        server_failed = Some(error.clone());
                        Err(error)
                    }
                },
            };
            results.push(result);
        }
        results
    }

    /// Sends one mail, in at most [`MOST_PER_MAIL`].
    async fn deliver(&self, message: &Message) -> Result<(), Failure> {
        let deadline = Instant::now() + MOST_PER_MAIL;
        let Ok(handed_over) = timeout_at(deadline, self.hand_over(message)).await else {
            return Err(Failure::Server(MailError::Failed(format!(
                "{TIMED_OUT} {} seconds",
                MOST_PER_MAIL.as_secs()
            ))));
        };
        let mut connection = handed_over?;
        // The server has the mail: what becomes of the goodbye changes nothing
        let goodbye = deadline.min(Instant::now() + MOST_FOR_GOODBYE);
        let _ = timeout_at(goodbye, connection.quit()).await;
        Ok(())
    }

    /// Connects and hands the mail to the server.
    async fn hand_over(&self, message: &Message) -> Result<AsyncSmtpConnection, Failure> {
        let mut connection = self.connect().await.map_err(Failure::Server)?;
        match connection
            .send(message.envelope(), &message.formatted())
            .await
        {
            Ok(_) => Ok(connection),
            Err(error) => Err(Failure::Address(MailError::Failed(match error.status() {
                Some(code) => format!("{REFUSED}{code})"),
                None => format!("the mail was not sent: {error}"),
            }))),
        }
    }

    /// A connection that is encrypted and logged in as the settings say. A
    /// server that cannot do so is told nothing more.
    async fn connect(&self) -> Result<AsyncSmtpConnection, MailError> {
        let server = (self.settings.host.as_str(), self.settings.port);
        let hello = ClientId::default();
        let (from_the_start, on_request, login) = match &self.settings.security {
            Security::None => (None, None, None),
            Security::StartTls(login) => (None, Some(self.tls()), login.as_ref()),
            Security::Tls(login) => (Some(self.tls()), None, login.as_ref()),
        };
        let failed = |what: &str, error: lettre::transport::smtp::Error| {
            MailError::Failed(format!("{what}: {}", without_addresses(&error)))
        };
        let no_tls = |error| failed(CANNOT_ENCRYPT, error);
        let from_the_start = from_the_start.transpose().map_err(no_tls)?;
        let on_request = on_request.transpose().map_err(no_tls)?;
        let mut connection =
            AsyncSmtpConnection::connect_tokio1(server, None, &hello, from_the_start, None)
                .await
                .map_err(|error| match of_encryption(&error) {
                    true => failed(CANNOT_ENCRYPT, error),
                    false => failed(CANNOT_CONNECT, error),
                })?;
        if let Some(tls) = on_request {
            connection.starttls(tls, &hello).await.map_err(no_tls)?;
        }
        if let Some(login) = login {
            let credentials = Credentials::new(login.user.clone(), login.password.clone());
            connection
                .auth(&[Mechanism::Plain, Mechanism::Login], &credentials)
                .await
                // An answer, or no way to log in that skali knows
                .map_err(
                    |error| match error.status().is_some() || error.is_client() {
                        true => failed(NO_LOGIN, error),
                        false => failed(CANNOT_CONNECT, error),
                    },
                )?;
        }
        Ok(connection)
    }

    /// The server's certificate has to be for its host name, and signed by
    /// one of the roots built into skali.
    fn tls(&self) -> Result<TlsParameters, lettre::transport::smtp::Error> {
        let tls = TlsParameters::builder(self.settings.host.clone());
        #[cfg(test)]
        let tls = match &self.root {
            Some(root) => tls.add_root_certificate(Certificate::from_der(root.clone())?),
            None => tls,
        };
        tls.build_rustls()
    }
}

/// Whether the connection failed at its encryption. A handshake fails as an
/// error of the connection, with the TLS library's refusal as invalid data.
fn of_encryption(error: &lettre::transport::smtp::Error) -> bool {
    let invalid_data = |source: &(dyn std::error::Error + 'static)| {
        source
            .downcast_ref::<std::io::Error>()
            .is_some_and(|error| error.kind() == std::io::ErrorKind::InvalidData)
    };
    let mut sources = std::iter::successors(error.source(), |error| (*error).source());
    error.is_tls() || sources.any(invalid_data)
}

/// An error of the connection as text. What the server answered may repeat an
/// address, so of an answer only the code is given.
fn without_addresses(error: &lettre::transport::smtp::Error) -> String {
    match error.status() {
        Some(code) => format!("the server answered {code}"),
        None => error.to_string(),
    }
}

impl Mailer for SmtpMailer {
    fn state(&self) -> StateRead<'_> {
        Box::pin(async {
            Ok(match self.settings.test_inbox {
                true => MailState::TestInbox,
                false => MailState::Configured,
            })
        })
    }

    fn sender(&self) -> SenderRead<'_> {
        Box::pin(async {
            Ok(Some(Sender {
                name: self.settings.from_name.clone(),
                address: self.settings.from.clone(),
            }))
        })
    }

    fn send<'a>(&'a self, mail: Mail) -> Pin<Box<dyn Future<Output = Sent> + Send + 'a>> {
        Box::pin(async move {
            // All are made before the first is sent: a mail that cannot be
            // made is sent to no one
            let messages = mail
                .to
                .iter()
                .map(|to| self.message(&mail, to, None))
                .collect::<Result<Vec<_>, _>>()?;
            let results = self.deliver_all(&messages).await;
            Ok(mail.to.iter().cloned().zip(results).collect())
        })
    }

    fn send_each(&self, mails: Vec<Mail>, reply_to: Option<String>) -> SentEach<'_> {
        Box::pin(async move {
            let messages = mails
                .iter()
                .flat_map(|mail| mail.to.iter().map(move |to| (mail, to)))
                .map(|(mail, to)| self.message(mail, to, reply_to.as_deref()))
                .collect::<Result<Vec<_>, _>>()?;
            Ok(self.deliver_all(&messages).await)
        })
    }
}

/// The sender in the context of an MCP tool (ADR 0031 §2).
pub(crate) fn refused_to_tools() -> Arc<dyn Mailer> {
    Arc::new(Refusing(MailError::NotAvailableToTools))
}

/// The sender of a test: keeps each mail for the test to read, sends
/// nothing, and answers that every address got it.
#[cfg(feature = "testing")]
#[derive(Default)]
pub(crate) struct Outbox {
    /// Each mail with the Reply-To it asked for.
    mails: std::sync::Mutex<Vec<(Mail, Option<String>)>>,
    /// What a test says each send ends with; a success when it says nothing.
    failure: std::sync::Mutex<Option<MailError>>,
    /// What a test says the state is; configured when it says nothing.
    state: std::sync::Mutex<Option<MailState>>,
    /// The sender's name a test gives; none when it gives none.
    sender_name: std::sync::Mutex<Option<String>>,
}

#[cfg(feature = "testing")]
impl Outbox {
    pub(crate) fn mails(&self) -> Vec<Mail> {
        self.kept().iter().map(|(mail, _)| mail.clone()).collect()
    }

    pub(crate) fn reply_tos(&self) -> Vec<Option<String>> {
        self.kept().iter().map(|(_, to)| to.clone()).collect()
    }

    pub(crate) fn fail(&self, error: MailError) {
        *self.failure.lock().expect("the outbox is not poisoned") = Some(error);
    }

    fn kept(&self) -> std::sync::MutexGuard<'_, Vec<(Mail, Option<String>)>> {
        self.mails.lock().expect("the outbox is not poisoned")
    }

    /// Keeps the mail, unless the test has made sends fail.
    fn take(&self, mail: Mail, reply_to: Option<String>) -> Result<(), MailError> {
        let failure = self.failure.lock().expect("the outbox is not poisoned");
        match failure.clone() {
            Some(error) => Err(error),
            None => {
                self.kept().push((mail, reply_to));
                Ok(())
            }
        }
    }

    pub(crate) fn set_sender_name(&self, name: &str) {
        *self.sender_name.lock().expect("the outbox is not poisoned") = Some(name.to_string());
    }

    pub(crate) fn set_state(&self, state: MailState) {
        *self.state.lock().expect("the outbox is not poisoned") = Some(state);
    }
}

#[cfg(feature = "testing")]
impl Mailer for Outbox {
    fn send<'a>(&'a self, mail: Mail) -> Pin<Box<dyn Future<Output = Sent> + Send + 'a>> {
        let addresses = mail.to.clone();
        let result = self.take(mail, None);
        let results = addresses
            .into_iter()
            .map(|to| (to, result.clone()))
            .collect();
        Box::pin(async { Ok(results) })
    }

    fn send_each(&self, mails: Vec<Mail>, reply_to: Option<String>) -> SentEach<'_> {
        let results = mails
            .into_iter()
            .map(|mail| self.take(mail, reply_to.clone()))
            .collect();
        Box::pin(async { Ok(results) })
    }

    fn state(&self) -> StateRead<'_> {
        let state = *self.state.lock().expect("the outbox is not poisoned");
        Box::pin(async move { Ok(state.unwrap_or(MailState::Configured)) })
    }

    fn sender(&self) -> SenderRead<'_> {
        let state = *self.state.lock().expect("the outbox is not poisoned");
        let set_up = !matches!(
            state,
            Some(MailState::NotConfigured | MailState::PasswordUnreadable)
        );
        let name = self
            .sender_name
            .lock()
            .expect("the outbox is not poisoned")
            .clone();
        Box::pin(async move {
            Ok(set_up.then(|| Sender {
                name,
                address: "noreply@example.org".to_string(),
            }))
        })
    }
}

#[cfg(test)]
mod tests {
    use std::process::ExitCode;
    use std::sync::Mutex;

    use skali_module_api::{Module, Permission, Rule, Tile, Tool};

    use super::*;

    use crate::config::{Config, Environment, Login};
    use crate::fake_smtp::{certificate, Encryption, FakeSmtp};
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
        let code = run_from(line, |_| None, build, vec![mailing(&seen)]);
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
            mail: Default::default(),
        };
        let called = crate::mcp::call(&state, None, "send_news", "{}").await;
        assert_eq!(
            called,
            Err("mail is not available to MCP tools".to_string())
        );
    }

    /// The settings of an unencrypted server on this machine.
    fn plain(port: u16) -> Smtp {
        Smtp {
            host: "127.0.0.1".to_string(),
            port,
            security: Security::None,
            from: "panel@club.example".to_string(),
            from_name: Some("Example Club".to_string()),
            test_inbox: false,
        }
    }

    fn news(to: &[&str]) -> Mail {
        Mail {
            to: to.iter().map(|to| to.to_string()).collect(),
            subject: "News".to_string(),
            text: "Hello".to_string(),
            attachments: Vec::new(),
        }
    }

    const THREE: [&str; 3] = ["ann@club.example", "bo@club.example", "cy@club.example"];

    #[tokio::test]
    async fn a_mail_to_three_addresses_returns_a_result_for_each() {
        let server = FakeSmtp::accepting().await;
        let sent = sender(Some(plain(server.port))).send(news(&THREE)).await;
        let delivered = THREE.map(|to| (to.to_string(), Ok(()))).to_vec();
        assert_eq!(sent, Ok(delivered));
    }

    #[tokio::test]
    async fn a_mail_to_three_addresses_is_three_mails_that_show_no_other_address() {
        let server = FakeSmtp::accepting().await;
        let _ = sender(Some(plain(server.port))).send(news(&THREE)).await;
        let mails = server.mails();
        let shown: Vec<(Vec<String>, Vec<&str>)> = mails
            .iter()
            .map(|mail| {
                let shown = THREE
                    .into_iter()
                    .filter(|to| mail.data.contains(to))
                    .collect();
                (mail.recipients.clone(), shown)
            })
            .collect();
        let own = THREE.map(|to| (vec![to.to_string()], vec![to])).to_vec();
        assert_eq!(shown, own);
    }

    #[tokio::test]
    async fn a_mail_is_from_the_configured_sender_who_also_gets_the_answers() {
        let server = FakeSmtp::accepting().await;
        let _ = sender(Some(plain(server.port)))
            .send(news(&["ann@club.example"]))
            .await;
        let data = server.mails()[0].data.clone();
        let headers: Vec<&str> = data
            .lines()
            .filter(|line| line.starts_with("From:") || line.starts_with("Reply-To:"))
            .collect();
        assert_eq!(
            headers,
            [
                "From: \"Example Club\" <panel@club.example>",
                "Reply-To: \"Example Club\" <panel@club.example>",
            ]
        );
    }

    #[tokio::test]
    async fn the_sender_read_has_the_configured_name_with_the_address() {
        let read = sender(Some(plain(25))).sender().await;

        assert_eq!(
            read,
            Ok(Some(Sender {
                name: Some("Example Club".to_string()),
                address: "panel@club.example".to_string(),
            }))
        );
    }

    #[tokio::test]
    async fn a_mail_with_a_reply_to_is_from_the_sender_and_answered_to_that_address() {
        let server = FakeSmtp::accepting().await;
        let _ = sender(Some(plain(server.port)))
            .send_each(
                vec![news(&["ann@club.example"])],
                Some("kim@club.example".to_string()),
            )
            .await;
        let data = server.mails()[0].data.clone();
        let headers: Vec<&str> = data
            .lines()
            .filter(|line| line.starts_with("From:") || line.starts_with("Reply-To:"))
            .collect();
        assert_eq!(
            headers,
            [
                "From: \"Example Club\" <panel@club.example>",
                "Reply-To: kim@club.example",
            ]
        );
    }

    #[tokio::test]
    async fn each_mail_has_a_message_id_of_its_own_at_the_sender_s_domain() {
        let server = FakeSmtp::accepting().await;
        let _ = sender(Some(plain(server.port)))
            .send(news(&["ann@club.example", "bo@club.example"]))
            .await;
        let ids: Vec<String> = server
            .mails()
            .iter()
            .filter_map(|mail| {
                mail.data
                    .lines()
                    .find_map(|line| line.strip_prefix("Message-ID: "))
                    .map(str::to_string)
            })
            .collect();
        let shaped = |id: &String| {
            id.starts_with('<')
                && id.ends_with("@club.example>")
                && id.len() > "<@club.example>".len()
        };
        assert_eq!(
            (ids.len(), ids.iter().all(shaped), ids.first() != ids.get(1)),
            (2, true, true),
            "{ids:?}"
        );
    }

    #[tokio::test]
    async fn an_attachment_is_sent_with_its_name_and_content_type() {
        let server = FakeSmtp::accepting().await;
        let mail = Mail {
            attachments: vec![skali_module_api::Attachment {
                name: "post.png".to_string(),
                content_type: "image/png".to_string(),
                bytes: b"picture".to_vec(),
            }],
            ..news(&["ann@club.example"])
        };
        let _ = sender(Some(plain(server.port))).send(mail).await;
        let data = server.mails()[0].data.clone();
        let parts = [
            "Content-Type: text/plain",
            "Content-Type: image/png",
            "filename=\"post.png\"",
            // "picture" in base64, or as it is
            "picture",
        ];
        let missing: Vec<&str> = parts
            .into_iter()
            .filter(|part| !data.contains(part))
            .collect();
        assert!(missing.is_empty(), "missing {missing:?} in {data}");
    }

    /// What is logged, kept for the test to read.
    #[derive(Clone, Default)]
    struct Logged(Arc<Mutex<Vec<u8>>>);

    impl std::io::Write for Logged {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(bytes);
            Ok(bytes.len())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    /// What a send to [`THREE`] through this server logs.
    async fn logged_send(server: &FakeSmtp) -> String {
        let modules = vec![Module::new("notes")
            .tile(Tile::new("notes").available_with("notes.read"))
            .permissions([Permission::new("read", Rule::LoggedIn)])];
        let db = TestDb::new().await;
        crate::database::migrate_command(Some(&db.url()), &modules)
            .await
            .unwrap();
        let state = AppState {
            layout: Arc::new(crate::PanelLayout::of_all(&modules)),
            modules: Arc::new(modules),
            pool: db.pool().await,
            config: Config {
                public_url: String::new(),
                environment: Environment::Production,
                client_ip_header: None,
            },
            mailer: sender(Some(plain(server.port))),
            mail: Default::default(),
        };
        let ctx = crate::http::system_context(state, "notes".to_string())
            .await
            .unwrap();
        let logged = Logged::default();
        let kept = logged.clone();
        let subscriber = tracing_subscriber::fmt()
            .with_writer(move || kept.clone())
            .with_env_filter("info,sqlx=off")
            .without_time()
            .with_ansi(false)
            .finish();
        {
            let _default = tracing::subscriber::set_default(subscriber);
            let _ = ctx.mail().send(news(&THREE)).await;
        }
        let logged = String::from_utf8(logged.0.lock().unwrap().clone()).unwrap();
        logged.trim_start().to_string()
    }

    #[tokio::test]
    async fn a_send_that_reached_everyone_logs_one_info_line_with_the_counts_and_no_address() {
        let server = FakeSmtp::accepting().await;
        assert_eq!(
            logged_send(&server).await,
            "INFO skali_server::mail: mail send done module=notes recipients=3 failed=0\n"
        );
    }

    #[tokio::test]
    async fn a_send_with_a_refused_address_logs_a_warning_with_the_reason_and_no_address() {
        let server = FakeSmtp::refusing("bo@club.example").await;
        assert_eq!(
            logged_send(&server).await,
            "WARN skali_server::mail: mail send done module=notes recipients=3 failed=1 \
             reasons=refused (550)\n"
        );
    }

    #[tokio::test]
    async fn a_send_to_a_server_that_cannot_be_reached_logs_cannot_connect_and_no_server_text() {
        let server = FakeSmtp::closing().await;
        assert_eq!(
            logged_send(&server).await,
            "WARN skali_server::mail: mail send done module=notes recipients=3 failed=3 \
             reasons=cannot connect\n"
        );
    }

    #[test]
    fn a_reason_for_the_log_is_short_and_holds_no_text_of_the_server() {
        let failed = |text: &str| MailError::Failed(text.to_string());
        let reasons = [
            failed("the mail server did not answer in 30 seconds"),
            failed("cannot connect to the mail server: 421 go away, ann@club.example"),
            failed("the mail server refused the mail (552)"),
            failed("the mail was not sent: broken pipe at ann@club.example"),
            MailError::NotConfigured,
        ]
        .map(|error| reason(&error));
        assert_eq!(
            reasons,
            [
                "timed out",
                "cannot connect",
                "refused (552)",
                "not sent",
                "mail is not configured"
            ]
        );
    }

    /// Every address of [`THREE`] failed, for this reason.
    fn all_failed(why: &str) -> Sent {
        let failed = THREE.map(|to| (to.to_string(), Err(MailError::Failed(why.to_string()))));
        Ok(failed.to_vec())
    }

    #[tokio::test(start_paused = true)]
    async fn a_server_that_does_not_answer_fails_the_whole_call_after_30_seconds() {
        let server = FakeSmtp::silent().await;
        let started = tokio::time::Instant::now();
        let mailer = sender(Some(plain(server.port)));
        // So that a send without a limit fails the test instead of hanging it
        let limit = std::time::Duration::from_secs(120);
        let sent = tokio::time::timeout(limit, mailer.send(news(&THREE)))
            .await
            .expect("the send ends by itself");
        let waited = started.elapsed().as_secs();
        // The server's task runs in real time again, to count its connections
        tokio::time::resume();
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        assert_eq!(
            (waited, server.connections(), sent),
            (
                30,
                1,
                all_failed("the mail server did not answer in 30 seconds")
            )
        );
    }

    #[tokio::test]
    async fn a_server_that_cannot_be_connected_to_is_tried_once_for_a_call() {
        let server = FakeSmtp::closing().await;
        let sent = sender(Some(plain(server.port))).send(news(&THREE)).await;
        let Ok(results) = sent else {
            panic!("no result for each address: {sent:?}");
        };
        let why = results[0].1.clone().unwrap_err().to_string();
        assert!(
            why.starts_with("cannot connect to the mail server"),
            "{why}"
        );
        assert_eq!((server.connections(), Ok(results)), (1, all_failed(&why)));
    }

    #[tokio::test]
    async fn a_refused_address_fails_alone_with_an_error_that_does_not_name_it() {
        let server = FakeSmtp::refusing("bo@club.example").await;
        let sent = sender(Some(plain(server.port))).send(news(&THREE)).await;
        let refused = MailError::Failed("the mail server refused the mail (550)".to_string());
        assert_eq!(
            sent,
            Ok(vec![
                ("ann@club.example".to_string(), Ok(())),
                ("bo@club.example".to_string(), Err(refused)),
                ("cy@club.example".to_string(), Ok(())),
            ])
        );
    }

    fn login() -> Option<Login> {
        Some(Login {
            user: "panel".to_string(),
            password: "a-password".to_string(),
        })
    }

    /// A sender that trusts the fake server's certificate.
    fn trusting(port: u16, security: Security) -> SmtpMailer {
        SmtpMailer {
            settings: Smtp {
                security,
                ..plain(port)
            },
            root: Some(certificate()),
        }
    }

    /// The commands of one mail, up to where the goodbye begins.
    fn before_quit(server: &FakeSmtp) -> Vec<String> {
        server
            .commands()
            .into_iter()
            .take_while(|command| command != "QUIT")
            .collect()
    }

    #[tokio::test]
    async fn with_starttls_the_login_and_the_mail_follow_the_encryption() {
        let server = FakeSmtp::encrypted(Encryption::OnRequest).await;
        let mailer = trusting(server.port, Security::StartTls(login()));
        let _ = mailer.send(news(&["ann@club.example"])).await;
        assert_eq!(
            before_quit(&server),
            ["EHLO", "STARTTLS", "(TLS)", "EHLO", "AUTH", "MAIL", "RCPT", "DATA"]
        );
    }

    #[tokio::test]
    async fn with_tls_the_connection_is_encrypted_from_the_start() {
        let server = FakeSmtp::encrypted(Encryption::FromTheStart).await;
        let mailer = trusting(server.port, Security::Tls(login()));
        let _ = mailer.send(news(&["ann@club.example"])).await;
        assert_eq!(
            before_quit(&server),
            ["(TLS)", "EHLO", "AUTH", "MAIL", "RCPT", "DATA"]
        );
    }

    #[tokio::test]
    async fn with_starttls_nothing_is_sent_to_a_server_that_does_not_offer_it() {
        let server = FakeSmtp::accepting().await;
        let mailer = trusting(server.port, Security::StartTls(login()));
        let _ = mailer.send(news(&["ann@club.example"])).await;
        let told: Vec<String> = before_quit(&server)
            .into_iter()
            .filter(|command| command != "EHLO")
            .collect();
        assert_eq!(told, Vec::<String>::new());
    }

    /// Why one mail to Ann through this sender failed.
    async fn why(mailer: &SmtpMailer) -> Option<Cause> {
        let sent = mailer.send(news(&["ann@club.example"])).await;
        let results = sent.expect("a result for each address");
        results[0].1.as_ref().err().map(cause)
    }

    #[tokio::test]
    async fn a_login_that_is_not_accepted_is_told_from_a_server_out_of_reach() {
        let server = FakeSmtp::refusing_login().await;
        let mailer = trusting(server.port, Security::StartTls(login()));
        assert_eq!(why(&mailer).await, Some(Cause::Login));
    }

    #[tokio::test]
    async fn a_certificate_that_is_not_trusted_fails_the_encryption() {
        let mut causes = Vec::new();
        for (encryption, security) in [
            (Encryption::FromTheStart, Security::Tls(login())),
            (Encryption::OnRequest, Security::StartTls(login())),
        ] {
            let server = FakeSmtp::encrypted(encryption).await;
            let mut mailer = trusting(server.port, security);
            mailer.root = None;
            causes.push(why(&mailer).await);
        }
        assert_eq!(causes, [Some(Cause::Encryption), Some(Cause::Encryption)]);
    }

    #[tokio::test(start_paused = true)]
    async fn a_server_that_does_not_answer_is_a_timeout() {
        let server = FakeSmtp::silent().await;
        let mailer = trusting(server.port, Security::None);
        assert_eq!(why(&mailer).await, Some(Cause::TimedOut));
    }

    #[tokio::test]
    async fn with_no_encryption_no_login_is_tried_though_the_server_offers_one() {
        let server = FakeSmtp::accepting().await;
        let _ = sender(Some(plain(server.port)))
            .send(news(&["ann@club.example"]))
            .await;
        assert_eq!(before_quit(&server), ["EHLO", "MAIL", "RCPT", "DATA"]);
    }

    /// `skali tick` of a module that mails, with these variables: how it
    /// ended, and what its send was answered.
    fn tick_with(set: &[(&str, String)]) -> (String, String) {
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
        let variable = |name: &str| {
            set.iter()
                .find(|(set, _)| *set == name)
                .map(|(_, value)| value.clone())
        };
        let code = run_from(line, variable, build, vec![mailing(&seen)]);
        // Dropped on a runtime, which dropping the database needs
        runtime.block_on(async { drop(db) });
        let answered = seen.lock().unwrap().clone();
        (format!("{code:?}"), answered)
    }

    #[test]
    fn the_tick_sends_through_the_configured_server() {
        // On a runtime of its own, which answers while the tick runs
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let server = runtime.block_on(FakeSmtp::accepting());
        let ran = tick_with(&[
            ("SKALI_SMTP_HOST", "127.0.0.1".to_string()),
            ("SKALI_SMTP_PORT", server.port.to_string()),
            ("SKALI_SMTP_TLS", "none".to_string()),
            ("SKALI_SMTP_FROM", "panel@club.example".to_string()),
        ]);
        assert_eq!(
            (ran.0, server.mails().len()),
            (format!("{:?}", ExitCode::SUCCESS), 1)
        );
    }

    #[test]
    fn the_tick_does_not_start_with_partly_filled_in_mail_settings() {
        let ran = tick_with(&[("SKALI_SMTP_HOST", "mail.club.example".to_string())]);
        assert_eq!(ran, (format!("{:?}", ExitCode::FAILURE), String::new()));
    }
}
