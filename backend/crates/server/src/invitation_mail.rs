//! The mail with the link of an account that has just got an address
//! (ADR 0037 §2), in the language in force.

use skali_module_api::{Mail, MailError, PLATFORM_ID};

use crate::http::AppState;
use crate::language::{self, Language};

/// Mails the invitation, when mail is set up, and says what became of it:
/// `sent`, `failed` or `not_configured`. The link is shown to the admin
/// whatever happens, so nothing here fails the action.
pub(crate) async fn send(state: &AppState, to: &str, name: &str, link: &str) -> &'static str {
    let language = language::in_force(&state.pool, &state.layout)
        .await
        .unwrap_or_else(|error| {
            tracing::warn!(%error, "could not read the language for an invitation");
            Language::En
        });
    let (subject, text) = texts(language, &state.layout.name, name, link);
    let mail = Mail {
        to: vec![to.to_string()],
        subject,
        text,
        attachments: Vec::new(),
    };
    // Logged as a module's send is, under skali's own name (ADR 0031 §3)
    let mailer = crate::mail::logged(state.mailer.clone(), PLATFORM_ID);
    let sent = mailer
        .send(mail)
        .await
        .and_then(|results| results.into_iter().try_for_each(|(_, result)| result));
    match sent {
        Ok(()) => "sent",
        Err(MailError::NotConfigured) => "not_configured",
        Err(_) => "failed",
    }
}

/// The subject and text of the invitation.
fn texts(language: Language, panel: &str, name: &str, link: &str) -> (String, String) {
    match language {
        Language::En => (
            format!("Your account at {panel}"),
            format!(
                "Hello {name},\n\nAn account has been made for you at {panel}. Choose your \
                 password here:\n\n{link}\n\nThe link works once and for 7 days.\n"
            ),
        ),
        Language::Sv => (
            format!("Ditt konto hos {panel}"),
            format!(
                "Hej {name},\n\nEtt konto har skapats åt dig hos {panel}. Välj ditt lösenord \
                 här:\n\n{link}\n\nLänken fungerar en gång och i 7 dagar.\n"
            ),
        ),
    }
}
