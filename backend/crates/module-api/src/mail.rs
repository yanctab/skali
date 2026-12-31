//! Outgoing mail (ADR 0031): skali has one sender, and a module reaches it
//! through [`Ctx::mail`](crate::Ctx::mail). It never holds SMTP settings.

use std::fmt;
use std::future::Future;
use std::pin::Pin;

use crate::ctx::{Actor, Directory, UserId};

/// One mail to send. There is no From, Reply-To or HTML body to set: skali
/// sends plain text, from the configured sender, which is also who the answers
/// go to unless the mail is sent with [`Outgoing::reply_to_actor`].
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

/// A mail to every admin: a [`Mail`] without the addresses, which a tile
/// never gets (ADR 0034 §2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MailToAdmins {
    pub subject: String,
    /// The body, as plain text.
    pub text: String,
    /// At most 10 MB in all.
    pub attachments: Vec<Attachment>,
}

/// A mail to one user by id: a [`Mail`] without the address, which a tile
/// never gets (ADR 0037 §6).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MailToUser {
    pub to: UserId,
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
    /// Mail is not set up: neither the deployment nor an admin has settings.
    NotConfigured,
    /// The mail has no address.
    NoRecipients,
    /// The mail has more than 50 addresses.
    TooManyRecipients,
    /// One of the addresses is not well formed. Which one is not said, so
    /// that the error can be logged.
    InvalidAddress,
    /// The attachments are over 10 MB in all.
    AttachmentsTooLarge,
    /// The mail was sent from an MCP tool, which may not: an LLM cannot
    /// have skali send mail.
    NotAvailableToTools,
    /// An attachment's content type is not a media type.
    InvalidAttachment,
    /// The user has no address: registered, disabled or deleted, or there is
    /// no account with that id.
    NoAddress,
    /// The mail asks for a Reply-To while the system acts, such as in the
    /// tick, or nobody is logged in.
    NoPersonActing,
    /// The mail to this address was not sent; the text says why. It holds
    /// no address, so that it can be logged.
    Failed(String),
}

impl fmt::Display for MailError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            MailError::InvalidAttachment => "an attachment's content type is not a media type",
            MailError::NoAddress => "the user has no address",
            MailError::NoPersonActing => "no person is acting, so nobody can be answered",
            MailError::Failed(why) => why,
            MailError::NotConfigured => "mail is not configured",
            MailError::NoRecipients => "the mail has no address",
            MailError::TooManyRecipients => "the mail has more than 50 addresses",
            MailError::InvalidAddress => "an address of the mail is not well formed",
            MailError::AttachmentsTooLarge => "the attachments are over 10 MB in all",
            MailError::NotAvailableToTools => "mail is not available to MCP tools",
        })
    }
}

impl std::error::Error for MailError {}

/// What a send ends with: a result per address, in the order given, or why
/// nothing was sent.
pub type Sent = Result<Vec<(String, Result<(), MailError>)>, MailError>;

/// What a send to users ends with: a result per mail, in the order given, or
/// why nothing was sent.
pub type SentToUsers = Result<Vec<(UserId, Result<(), MailError>)>, MailError>;

/// What a send of several mails ends with: a result per mail, in the order
/// given, or why nothing was sent.
pub type SentEach<'a> =
    Pin<Box<dyn Future<Output = Result<Vec<Result<(), MailError>>, MailError>> + Send + 'a>>;

/// Whether mail is set up, as `ctx.mail().state()` reads it: for a tile to
/// say to its user what becomes of a mail. It holds nothing of the settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MailState {
    /// Nothing is set up: a send fails with [`MailError::NotConfigured`].
    NotConfigured,
    /// The server is a test inbox: it keeps each mail for someone to read,
    /// and delivers none to its address.
    TestInbox,
    /// Mail is set up and is sent to its addresses.
    Configured,
    /// The stored password cannot be read with the deployment's key, so mail
    /// is not set up (ADR 0033 §2).
    PasswordUnreadable,
}

/// What a read of the [`MailState`] ends with.
pub type StateRead<'a> = Pin<Box<dyn Future<Output = Result<MailState, MailError>> + Send + 'a>>;

/// Whom mails are sent from, as every recipient sees it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sender {
    /// The name beside the address, when one is set.
    pub name: Option<String>,
    pub address: String,
}

/// What a read of the [`Sender`] ends with.
pub type SenderRead<'a> =
    Pin<Box<dyn Future<Output = Result<Option<Sender>, MailError>> + Send + 'a>>;

/// The mail sender, provided by skali. A tile uses it through
/// [`Ctx::mail`](crate::Ctx::mail) and never implements it.
pub trait Mailer: Send + Sync {
    fn send<'a>(&'a self, mail: Mail) -> Pin<Box<dyn Future<Output = Sent> + Send + 'a>>;

    /// Sends several mails, each with one address, with `reply_to` as the
    /// Reply-To of all of them in place of the sender's address. A server
    /// that cannot be reached is tried once for all of them.
    fn send_each(&self, mails: Vec<Mail>, reply_to: Option<String>) -> SentEach<'_>;

    fn state(&self) -> StateRead<'_>;

    fn sender(&self) -> SenderRead<'_>;
}

/// The mail call of one context.
pub struct Outgoing<'a> {
    pub(crate) mailer: &'a dyn Mailer,
    /// Where the addresses of users are read.
    pub(crate) directory: &'a dyn Directory,
    pub(crate) actor: &'a Actor,
    /// Set where the answers go to the actor.
    pub(crate) reply: bool,
}

impl Outgoing<'_> {
    /// Sends the mail at once, one to each address, with no queue and no
    /// retry. What to do about a failure is the caller's. It checks no
    /// permission: who may make a module send is decided by the route or
    /// command that does.
    pub async fn send(&self, mail: Mail) -> Sent {
        let reply_to = self.reply_to()?;
        check(&mail)?;
        let Some(reply_to) = reply_to else {
            return self.mailer.send(mail).await;
        };
        let to = mail.to.clone();
        let one_each = to
            .iter()
            .map(|address| Mail {
                to: vec![address.clone()],
                ..mail.clone()
            })
            .collect();
        let results = self.mailer.send_each(one_each, Some(reply_to)).await?;
        Ok(to.into_iter().zip(results).collect())
    }

    /// The same calls, for a mail that a person sends by hand: its answers go
    /// to the address of the person acting, which the tile never sees. A send
    /// is refused when the system acts, such as in the tick (ADR 0037 §6).
    pub fn reply_to_actor(self) -> Self {
        Outgoing {
            reply: true,
            ..self
        }
    }

    /// Sends one mail per entry to the address of its user, which the tile
    /// never gets, and gives a result for each. A user without an address
    /// gets no mail: the result is [`MailError::NoAddress`]. 1 to 50 mails;
    /// otherwise the rules of [`send`](Outgoing::send).
    pub async fn send_to_users(&self, mails: Vec<MailToUser>) -> SentToUsers {
        let reply_to = self.reply_to()?;
        if mails.is_empty() {
            return Err(MailError::NoRecipients);
        }
        if mails.len() > MOST_RECIPIENTS {
            return Err(MailError::TooManyRecipients);
        }
        for mail in &mails {
            check_attachments(&mail.attachments)?;
        }
        // Refuses an MCP tool before any address is read
        self.mailer.state().await?;
        let ids: Vec<UserId> = mails.iter().map(|mail| mail.to).collect();
        let addresses = self
            .directory
            .user_addresses(&ids)
            .await
            .map_err(|_| MailError::Failed("the users could not be read".to_string()))?;
        let mut sendable = Vec::new();
        // What is known of each before anything is sent; `None` for one to send
        let mut results = Vec::new();
        for mail in mails {
            let MailToUser {
                to,
                subject,
                text,
                attachments,
            } = mail;
            let refused = match addresses.get(&to) {
                None => Some(MailError::NoAddress),
                Some(address) if !well_formed_address(address) => Some(MailError::InvalidAddress),
                Some(address) => {
                    sendable.push(Mail {
                        to: vec![address.clone()],
                        subject,
                        text,
                        attachments,
                    });
                    None
                }
            };
            results.push((to, refused));
        }
        let sent = match sendable.is_empty() {
            true => Vec::new(),
            false => self.mailer.send_each(sendable, reply_to).await?,
        };
        let mut sent = sent.into_iter();
        Ok(results
            .into_iter()
            .map(|(to, refused)| {
                let result = match refused {
                    Some(error) => Err(error),
                    None => sent.next().unwrap_or_else(|| {
                        Err(MailError::Failed("the mail was not sent".to_string()))
                    }),
                };
                (to, result)
            })
            .collect())
    }

    /// The Reply-To of a send: none unless it was asked for.
    fn reply_to(&self) -> Result<Option<String>, MailError> {
        match (self.reply, self.actor.user()) {
            (false, _) => Ok(None),
            (true, Some(user)) => Ok(Some(user.email.clone())),
            (true, None) => Err(MailError::NoPersonActing),
        }
    }

    /// Sends one mail to each admin, by the rules of [`send`](Outgoing::send),
    /// and gives how many it reached. A tile never learns who the admins are;
    /// skali logs a failure without the address. With no admin nothing is
    /// sent and the number is 0; of more than 50, the first 50 by user id get
    /// it.
    pub async fn send_to_admins(&self, mail: MailToAdmins) -> Result<usize, MailError> {
        // Refuses an MCP tool also when there is no admin
        self.mailer.state().await?;
        let mut to = self
            .directory
            .admin_addresses()
            .await
            .map_err(|_| MailError::Failed("the admins could not be read".to_string()))?;
        // One stored address that is not well formed would refuse them all
        to.retain(|address| well_formed_address(address));
        to.truncate(MOST_RECIPIENTS);
        if to.is_empty() {
            return Ok(0);
        }
        let MailToAdmins {
            subject,
            text,
            attachments,
        } = mail;
        let sent = self
            .send(Mail {
                to,
                subject,
                text,
                attachments,
            })
            .await?;
        Ok(sent.iter().filter(|(_, result)| result.is_ok()).count())
    }

    /// Whether mail is set up now: an admin can change it at any time, so
    /// read it when it is shown and do not keep it. An error means that it
    /// could not be read, or that the caller is an MCP tool.
    pub async fn state(&self) -> Result<MailState, MailError> {
        self.mailer.state().await
    }

    /// Whom mails are sent from now, for a tile to show its user a mail
    /// before it is sent; `None` when mail is not set up. Every recipient
    /// sees it. A tile cannot set it. An error is as for
    /// [`state`](Outgoing::state).
    pub async fn sender(&self) -> Result<Option<Sender>, MailError> {
        self.mailer.sender().await
    }

    /// The address of the [`sender`](Outgoing::sender) alone.
    pub async fn sender_address(&self) -> Result<Option<String>, MailError> {
        Ok(self.sender().await?.map(|sender| sender.address))
    }
}

const MOST_RECIPIENTS: usize = 50;
const MOST_ATTACHMENT_BYTES: usize = 10 * 1024 * 1024;

/// Refuses a mail that is not valid, before any of it is sent.
fn check(mail: &Mail) -> Result<(), MailError> {
    if mail.to.is_empty() {
        return Err(MailError::NoRecipients);
    }
    if mail.to.len() > MOST_RECIPIENTS {
        return Err(MailError::TooManyRecipients);
    }
    if !mail.to.iter().all(|address| well_formed_address(address)) {
        return Err(MailError::InvalidAddress);
    }
    check_attachments(&mail.attachments)
}

fn check_attachments(attachments: &[Attachment]) -> Result<(), MailError> {
    let attached: usize = attachments.iter().map(|file| file.bytes.len()).sum();
    if attached > MOST_ATTACHMENT_BYTES {
        return Err(MailError::AttachmentsTooLarge);
    }
    Ok(())
}

/// Whether this is one bare address, `name@domain`: no display name, no
/// list, no quoting and nothing that could start another header line. It is
/// the rule by which [`Outgoing::send`] refuses a whole mail, so a module
/// that keeps addresses checks them with it before it keeps one.
pub fn well_formed_address(address: &str) -> bool {
    let Some((name, domain)) = address.split_once('@') else {
        return false;
    };
    let plain = |c: char| !(c.is_whitespace() || c.is_control() || "()<>[]:;@\\,\"".contains(c));
    let label = |label: &str| {
        !label.is_empty()
            && !label.starts_with('-')
            && !label.ends_with('-')
            && label.chars().all(|c| c.is_alphanumeric() || c == '-')
    };
    name.split('.')
        .all(|part| !part.is_empty() && part.chars().all(plain))
        && domain.split('.').all(label)
}
