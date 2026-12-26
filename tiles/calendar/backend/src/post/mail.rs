//! The weekly mail of the weekend post, which the tick sends.

use chrono::{DateTime, NaiveDate, Utc};
use skali_module_api::sqlx;
use skali_module_api::{Attachment, Ctx, Mail, Sent};

use super::{mail_recipients, mail_sendings, mail_settings, routes, template, weekend};
use crate::zone;

/// The line of the mail before the post text.
const LEAD: &str = "Här är veckans inlägg om hemmamatcherna.";

/// Sends the post of the first weekend after the mail's last weekday, by the
/// club's dates, until that weekend has started. An error is a post that
/// could not be made or recorded; a mail that was not sent is only logged.
pub async fn scheduled(ctx: &Ctx, now: DateTime<Utc>) -> Result<(), String> {
    let failed =
        |_: sqlx::Error| "could not mail the weekend post: the database failed".to_string();
    let settings = mail_settings::load(ctx.db()).await.map_err(failed)?;
    if !settings.enabled {
        return Ok(());
    }
    let today = now.with_timezone(&zone::of(ctx)).date_naive();
    let sending_day = weekend::last(settings.weekday, today);
    let (saturday, sunday) = weekend::after(sending_day);
    if today >= saturday {
        return Ok(());
    }
    // Committed only when the mail is ready, so that a weekend whose mail
    // could not be made is left to the next tick
    let mut claim = ctx.db().begin().await.map_err(failed)?;
    if !mail_sendings::claim(&mut claim, saturday).await.map_err(failed)? {
        return Ok(());
    }
    let composed = compose(ctx, &settings.subject_template, saturday, sunday)
        .await
        .ok_or("could not make the weekend post")?;
    let Some(mut mail) = composed else {
        mail_sendings::finish(&mut *claim, saturday, "no_games", None)
            .await
            .map_err(failed)?;
        return claim.commit().await.map_err(failed);
    };
    let recipients = mail_recipients::list(ctx.db()).await.map_err(failed)?;
    mail.to = recipients
        .into_iter()
        .map(|recipient| recipient.address)
        .collect();
    if mail.to.is_empty() {
        mail_sendings::finish(&mut *claim, saturday, "no_recipients", None)
            .await
            .map_err(failed)?;
        return claim.commit().await.map_err(failed);
    }
    claim.commit().await.map_err(failed)?;
    let (result, reason) = outcome(ctx.mail().send(mail).await);
    if let Some(reason) = &reason {
        tracing::warn!(reason, "the weekend post was not mailed");
    }
    mail_sendings::finish(ctx.db(), saturday, result, reason)
        .await
        .map_err(failed)?;
    Ok(())
}

/// The result of a send, and why it failed. It failed when no address got
/// the mail.
fn outcome(sent: Sent) -> (&'static str, Option<String>) {
    let error = match sent {
        Err(error) => error,
        Ok(results) => {
            if results.iter().any(|(_, sent)| sent.is_ok()) {
                return ("sent", None);
            }
            match results.into_iter().find_map(|(_, sent)| sent.err()) {
                Some(error) => error,
                None => return ("sent", None),
            }
        }
    };
    ("failed", Some(error.to_string()))
}

/// The mail of a weekend, to nobody yet: every home game of it in the post.
/// There is none for a weekend without home games, and `None` around that
/// when the post cannot be made.
async fn compose(
    ctx: &Ctx,
    subject: &str,
    saturday: NaiveDate,
    sunday: NaiveDate,
) -> Option<Option<Mail>> {
    let weekend = routes::home_weekend(ctx, saturday, sunday).await?;
    if weekend.listed.days.is_empty() {
        return Some(None);
    }
    let made = routes::make(ctx, &weekend.settings, weekend.listed.days).await?;
    let (lead, attachment) = match made.picture {
        Ok(bytes) => (
            LEAD.to_string(),
            Some(Attachment {
                name: format!("hemmamatcher-{saturday}.png"),
                content_type: "image/png".to_string(),
                bytes,
            }),
        ),
        Err(refused) => (format!("{LEAD}\n\n{}", no_picture(refused)), None),
    };
    Some(Some(Mail {
        to: Vec::new(),
        subject: template::subject(subject, saturday, sunday),
        text: format!("{lead}\n\n{}", made.text),
        attachments: attachment.into_iter().collect(),
    }))
}

/// The line that says why the mail has no picture, from the reason the
/// drawing gave.
fn no_picture(refused: &str) -> String {
    let why = match refused {
        "no_background" => "det finns ingen bakgrundsbild",
        "too_many_games_for_area" => "matcherna får inte plats i bildens textyta",
        _ => "bilden gick inte att rita",
    };
    format!("Bilden kunde inte göras: {why}.")
}
