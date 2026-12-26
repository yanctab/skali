//! Outgoing mail (ADR 0031): skali has one sender, and a module reaches it
//! through [`Ctx::mail`](crate::Ctx::mail). It never holds SMTP settings.

use std::fmt;
use std::future::Future;
use std::pin::Pin;

/// One mail to send. There is no From, Reply-To or HTML body to set: skali
/// sends plain text, from the configured sender.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mail {
    /// The addresses, 1 to 50 of them. Each gets a mail of its own.
    pub to: Vec<String>,
    pub subject: String,
    /// The body, as plain text.
    pub text: String,
    /// At most 10 MB in all.
    pub attachments: Vec<Attachment>,
}

/// One file sent with a mail.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attachment {
    /// The file name the recipient sees.
    pub name: String,
    /// The media type, such as `image/png`.
    pub content_type: String,
    pub bytes: Vec<u8>,
}

/// Why a mail was not sent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MailError {
    /// The deployment has no SMTP settings.
    NotConfigured,
}

impl fmt::Display for MailError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            MailError::NotConfigured => "mail is not configured",
        })
    }
}

impl std::error::Error for MailError {}

/// What a send ends with: a result per address, in the order given, or why
/// nothing was sent.
pub type Sent = Result<Vec<(String, Result<(), MailError>)>, MailError>;

/// The mail sender, provided by skali. A tile uses it through
/// [`Ctx::mail`](crate::Ctx::mail) and never implements it.
pub trait Mailer: Send + Sync {
    fn send<'a>(&'a self, mail: Mail) -> Pin<Box<dyn Future<Output = Sent> + Send + 'a>>;
}

/// The mail call of one context.
pub struct Outgoing<'a>(pub(crate) &'a dyn Mailer);

impl Outgoing<'_> {
    /// Sends the mail at once, one to each address, with no queue and no
    /// retry. What to do about a failure is the caller's. It checks no
    /// permission: who may make a module send is decided by the route or
    /// command that does.
    pub async fn send(&self, mail: Mail) -> Sent {
        self.0.send(mail).await
    }
}
