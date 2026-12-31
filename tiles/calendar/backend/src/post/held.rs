//! The mail that says that the weekly mail is held.

use chrono::NaiveDate;
use skali_module_api::sqlx;
use skali_module_api::{Ctx, Mail, MailError, MailToAdmins};

use super::mail_recipients::{self, List};
use super::routes::Refusal;
use super::texts::Texts;
use super::{mail_sendings, names, template, texts};

/// The page the mail links to.
const PAGE: &str = "/calendar/weekend-post";

/// Tells those on the held list, or every admin when it is empty, that the
/// weekend of `saturday` is held and why: once a weekend. A mail that reaches
/// nobody is logged and left to a later tick.
pub async fn tell(
    ctx: &Ctx,
    saturday: NaiveDate,
    sunday: NaiveDate,
    refused: &Refusal,
) -> Result<(), sqlx::Error> {
    let list = mail_recipients::list(ctx.db(), List::Held).await?;
    if !mail_sendings::take_telling(ctx.db(), saturday).await? {
        return Ok(());
    }
    let language = names::in_force(ctx);
    let texts = texts::of(language);
    let days = template::subject("{date}", saturday, sunday, language);
    let subject = (texts.held_subject)(&days);
    let why = why(texts, refused);
    let todo = match refused.reason {
        "no_background" => texts.held_upload,
        "render_failed" => texts.held_new_background,
        _ => texts.held_by_hand,
    };
    let text = (texts.held_text)(&days, &why, todo, &ctx.page_url(PAGE));
    let to: Vec<String> = list.into_iter().map(|one| one.address).collect();
    let reached = if to.is_empty() {
        let mail = MailToAdmins {
            subject,
            text,
            attachments: Vec::new(),
        };
        ctx.mail().send_to_admins(mail).await
    } else {
        let mail = Mail {
            to,
            subject,
            text,
            attachments: Vec::new(),
        };
        let sent = ctx.mail().send(mail).await;
        sent.map(|results| results.iter().filter(|(_, sent)| sent.is_ok()).count())
    };
    if !matches!(reached, Ok(1..)) {
        let reason = reached.err().as_ref().map(MailError::to_string);
        tracing::warn!(
            reason,
            "nobody was told that the weekend post's mail is held"
        );
        mail_sendings::untold(ctx.db(), saturday).await?;
    }
    Ok(())
}

/// Why the picture cannot be made, as a sentence.
fn why(texts: &Texts, refused: &Refusal) -> String {
    let game = refused.game.as_ref().map(|game| game.name.as_str());
    match (refused.reason, game, refused.side) {
        ("no_background", _, _) => texts.held_no_background.to_string(),
        ("row_too_wide_for_area", Some(game), Some("home")) => (texts.held_home_too_wide)(game),
        ("row_too_wide_for_area", Some(game), _) => (texts.held_away_too_wide)(game),
        ("too_many_games_for_area", _, _) => texts.held_do_not_fit.to_string(),
        _ => texts.held_not_drawn.to_string(),
    }
}
