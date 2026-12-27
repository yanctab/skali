//! What a user is told before the weekend post is mailed: what would go
//! wrong, or reach nobody.

use chrono::{DateTime, Utc};
use skali_module_api::serde::Serialize;
use skali_module_api::MailState;

use super::routes::Refusal;

/// One thing to tell.
#[derive(Debug, Serialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Check {
    pub code: &'static str,
    /// Whether it stops a send; `no_recipients` only one to everyone.
    pub blocks: bool,
    /// The game whose row is too wide for the picture.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub game: Option<String>,
    /// Which of that row's names is too wide: `home` or `away`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub side: Option<&'static str>,
    /// When the weekend's post went out already.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sent_at: Option<DateTime<Utc>>,
    /// The name of who sent it then, or `null` for the weekly mail.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub by: Option<Option<String>>,
    /// How many got it then.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reached: Option<usize>,
}

/// A check that stops a send, with nothing more to say.
fn blocking_check(code: &'static str) -> Check {
    Check {
        code,
        blocks: true,
        game: None,
        side: None,
        sent_at: None,
        by: None,
        reached: None,
    }
}

/// The weekend's post has gone out already.
pub struct SentAlready {
    pub at: DateTime<Utc>,
    /// The name of who sent it; nobody for the weekly mail.
    pub by: Option<String>,
    pub reached: usize,
}

/// What the checks are made of.
pub struct Facts<'a> {
    pub mail: MailState,
    pub recipients: usize,
    /// Whether the weekend has home games at all.
    pub home_games: bool,
    /// Whether any of them is ticked.
    pub rows: bool,
    pub background: bool,
    /// Why the picture of the ticked rows cannot be drawn.
    pub refused: Option<&'a Refusal>,
    pub sent: Option<SentAlready>,
}

/// The checks, in the order they are told.
pub fn list(facts: Facts) -> Vec<Check> {
    let mut checks = Vec::new();
    match facts.mail {
        MailState::NotConfigured => checks.push(blocking_check("mail_not_configured")),
        MailState::PasswordUnreadable => checks.push(blocking_check("mail_password_unreadable")),
        MailState::TestInbox => checks.push(Check {
            blocks: false,
            ..blocking_check("test_inbox")
        }),
        MailState::Configured => {}
    }
    if facts.recipients == 0 {
        checks.push(blocking_check("no_recipients"));
    }
    if !facts.home_games {
        checks.push(blocking_check("no_home_games"));
    } else if !facts.rows {
        checks.push(blocking_check("no_rows"));
    }
    if !facts.background {
        checks.push(blocking_check("no_background"));
    }
    if let Some(refusal) = facts.refused {
        // A missing background is told above, also when nothing is drawn
        if refusal.reason != "no_background" {
            checks.push(Check {
                game: refusal.game.clone(),
                side: refusal.side,
                ..blocking_check(refusal.reason)
            });
        }
    }
    if let Some(sent) = facts.sent {
        checks.push(Check {
            blocks: false,
            sent_at: Some(sent.at),
            by: Some(sent.by),
            reached: Some(sent.reached),
            ..blocking_check("sent_already")
        });
    }
    checks
}

/// The first check that stops a send, to everyone or to the sender only.
pub fn blocking(checks: &[Check], to_everyone: bool) -> Option<&'static str> {
    checks
        .iter()
        .find(|check| check.blocks && (to_everyone || check.code != "no_recipients"))
        .map(|check| check.code)
}
