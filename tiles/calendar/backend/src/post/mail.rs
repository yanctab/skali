//! The mail of the weekend post: weekly by the tick, or at once when asked.

use std::future::Future;

use chrono::{DateTime, NaiveDate, Utc};
use skali_module_api::serde::Deserialize;
use skali_module_api::serde_json::json;
use skali_module_api::sqlx;
use skali_module_api::{Attachment, Ctx, Mail, Sent};

use super::mail_recipients::{self, List};
use super::mail_sendings::{self, Outcome};
use super::routes::Refusal;
use super::texts::Texts;
use super::{held, mail_settings, names, routes, template, texts, weekend};
use crate::zone;

/// Sends the post of the first weekend after the mail's last weekday, by the
/// club's dates, until that weekend has started. A weekend whose picture cannot
/// be made is held. A mail that was not sent is recorded and logged; an error is a post that could not be made or
/// recorded.
///
/// `send` is the mail call, given so that a test can have some addresses
/// fail.
pub async fn scheduled<F>(
    ctx: &Ctx,
    now: DateTime<Utc>,
    send: impl FnOnce(Mail) -> F,
) -> Result<(), String>
where
    F: Future<Output = Sent>,
{
    let failed =
        |_: sqlx::Error| "could not mail the weekend post: the database failed".to_string();
    let settings = mail_settings::load(ctx.db(), names::in_force(ctx))
        .await
        .map_err(failed)?;
    if !settings.enabled {
        return Ok(());
    }
    let today = now.with_timezone(&zone::of(ctx)).date_naive();
    let Some((saturday, sunday)) = weekly(settings.weekday, today) else {
        return Ok(());
    };
    // Committed only when the mail is ready, so that a weekend whose mail
    // could not be made is left to the next tick
    let mut claim = ctx.db().begin().await.map_err(failed)?;
    let claimed = mail_sendings::claim(&mut claim, saturday)
        .await
        .map_err(failed)?;
    let Some(before) = claimed else {
        return Ok(());
    };
    let composed = compose(ctx, &settings.subject_template, saturday, sunday)
        .await
        .ok_or("could not make the weekend post")?;
    if matches!(composed, Composed::NoGames) {
        let outcome = unsent("no_games", before.reached);
        mail_sendings::finish(&mut *claim, saturday, outcome)
            .await
            .map_err(failed)?;
        return claim.commit().await.map_err(failed);
    }
    let mut recipients = mail_recipients::list(ctx.db(), List::Recipients)
        .await
        .map_err(failed)?;
    // Some have the post already: only those it failed for are left
    if !before.reached.is_empty() {
        recipients.retain(|recipient| before.unreached.contains(&recipient.id));
    }
    let (ids, addresses): (Vec<i64>, Vec<String>) = recipients
        .into_iter()
        .map(|recipient| (recipient.id, recipient.address))
        .unzip();
    if ids.is_empty() {
        // Those left can also have been taken off the list since
        let result = if before.reached.is_empty() {
            "no_recipients"
        } else {
            "sent"
        };
        let outcome = unsent(result, before.reached);
        mail_sendings::finish(&mut *claim, saturday, outcome)
            .await
            .map_err(failed)?;
        return claim.commit().await.map_err(failed);
    }
    let mut mail = match composed {
        Composed::Ready(mail) => mail,
        // Some have the post already, so what those left missed stays recorded
        Composed::Held(_) if !before.reached.is_empty() => return Ok(()),
        Composed::Held(refused) => {
            let (game, side) = (refused.game.as_ref(), refused.side);
            mail_sendings::hold(&mut claim, saturday, refused.reason, game, side)
                .await
                .map_err(failed)?;
            claim.commit().await.map_err(failed)?;
            return held::tell(ctx, saturday, sunday, &refused)
                .await
                .map_err(failed);
        }
        Composed::NoGames => return Ok(()),
    };
    mail.to = addresses;
    claim.commit().await.map_err(failed)?;
    let outcome = attempted(&ids, before.reached, send(mail).await);
    if let Some(reason) = &outcome.reason {
        let result = outcome.result;
        tracing::warn!(result, reason, "the weekend post was not mailed to all");
    }
    mail_sendings::finish(ctx.db(), saturday, outcome)
        .await
        .map_err(failed)?;
    Ok(())
}

/// The weekend whose post the weekly mail sends on `today` when it goes out
/// on `weekday`, if it sends one that day: the first after the last
/// `weekday`, until that weekend has started.
fn weekly(weekday: i16, today: NaiveDate) -> Option<(NaiveDate, NaiveDate)> {
    let (saturday, sunday) = weekend::after(weekend::last(weekday, today));
    (today < saturday).then_some((saturday, sunday))
}

/// A send-now: how it went, and for each address it was sent to why that one
/// got nothing, when it did not.
pub struct SentNow {
    pub outcome: Outcome,
    pub addresses: Vec<(String, Option<String>)>,
}

/// Sends the mail to `addresses`, the recipients `ids`.
pub(super) async fn send_to<F>(
    mut mail: Mail,
    ids: &[i64],
    addresses: Vec<String>,
    send: impl FnOnce(Mail) -> F,
) -> SentNow
where
    F: Future<Output = Sent>,
{
    mail.to = addresses.clone();
    let sent = send(mail).await;
    let why = |address: usize| match &sent {
        Ok(results) => results[address].1.as_ref().err().map(ToString::to_string),
        Err(error) => Some(error.to_string()),
    };
    let addresses = addresses
        .into_iter()
        .enumerate()
        .map(|(at, address)| (address, why(at)))
        .collect();
    SentNow {
        outcome: attempted(ids, Vec::new(), sent),
        addresses,
    }
}

/// What the dialog of "To everyone" showed when it was confirmed.
#[derive(Clone, Deserialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Saw {
    pub saturday: NaiveDate,
    pub sent_at: Option<DateTime<Utc>>,
}

/// What a press of "To everyone" came to.
pub enum ToAll {
    /// What the dialog said no longer holds: why, and nothing was sent.
    Refused(&'static str),
    Sent(SentNow),
}

/// Sends the mail to the recipients `ids` as the sending of the weekend that
/// starts on `saturday`, by the one acting. `seen` is when the sender saw that
/// it had gone out.
pub(crate) async fn send_as_weekends<F>(
    ctx: &Ctx,
    saturday: NaiveDate,
    seen: Option<DateTime<Utc>>,
    mail: Mail,
    ids: &[i64],
    addresses: Vec<String>,
    send: impl FnOnce(Mail) -> F,
) -> Result<ToAll, String>
where
    F: Future<Output = Sent>,
{
    let failed =
        |_: sqlx::Error| "could not mail the weekend post: the database failed".to_string();
    let by = ctx.actor().user().map(|user| user.id);
    let claimed = mail_sendings::claim_again(ctx.db(), saturday, seen, by)
        .await
        .map_err(failed)?;
    let Some(before) = claimed else {
        let state = mail_sendings::state(ctx.db(), saturday)
            .await
            .map_err(failed)?;
        return Ok(ToAll::Refused(if state.under_way {
            "sending_under_way"
        } else {
            "sent_since"
        }));
    };
    let mut sent = send_to(mail, ids, addresses, send).await;
    let outcome = &mut sent.outcome;
    // Those who got it before still have it, so the tick tries only those
    // this sending missed
    if !before.reached.is_empty() {
        outcome.reached.extend(before.reached);
        outcome.reached.sort_unstable();
        outcome.reached.dedup();
        if outcome.result == "failed" {
            outcome.result = "partly_failed";
        }
    }
    mail_sendings::finish(ctx.db(), saturday, outcome.clone())
        .await
        .map_err(failed)?;
    Ok(ToAll::Sent(sent))
}

/// Says in the audit log that the post was sent to everyone: numbers, and the
/// sender by id, as the log holds no address or name (ADR 0016).
pub(super) async fn audit_to_everyone(
    ctx: &Ctx,
    recipients: usize,
    failed: usize,
    again: bool,
    names_changed: usize,
) -> Result<(), ()> {
    let details = json!({
        "recipients": recipients,
        "sent": recipients - failed,
        "failed": failed,
        "again": again,
        "by": ctx.actor().user().map(|user| user.id),
        "names_changed": names_changed,
    });
    let action = "calendar.weekend_post.sent_to_everyone";
    ctx.audit(action, None, details).await.map_err(|_| ())
}

/// The outcome when nothing was to be sent.
fn unsent(result: &'static str, reached: Vec<i64>) -> Outcome {
    Outcome {
        result,
        reason: None,
        reached,
        unreached: Vec::new(),
    }
}

/// The outcome of a send to the recipients `ids`, whose results come in the
/// same order, after `reached` got the post earlier.
fn attempted(ids: &[i64], mut reached: Vec<i64>, sent: Sent) -> Outcome {
    let mut unreached = Vec::new();
    let mut reason = None;
    match sent {
        Ok(results) => {
            for (id, (_, sent)) in ids.iter().zip(results) {
                match sent {
                    Ok(()) => reached.push(*id),
                    Err(error) => {
                        unreached.push(*id);
                        reason.get_or_insert_with(|| error.to_string());
                    }
                }
            }
        }
        Err(error) => {
            unreached = ids.to_vec();
            reason = Some(error.to_string());
        }
    }
    let result = if unreached.is_empty() {
        "sent"
    } else if reached.is_empty() {
        "failed"
    } else {
        "partly_failed"
    };
    Outcome {
        result,
        reason,
        reached,
        unreached,
    }
}

/// What the weekly mail of a weekend comes to.
enum Composed {
    /// The weekend has no home games, so there is no mail.
    NoGames,
    /// The picture cannot be made, and the mail does not go without it.
    Held(Refusal),
    /// The mail, to nobody yet.
    Ready(Mail),
}

/// The mail of a weekend, with every home game of it in the post; `None` when
/// the post cannot be made.
async fn compose(
    ctx: &Ctx,
    subject: &str,
    saturday: NaiveDate,
    sunday: NaiveDate,
) -> Option<Composed> {
    let weekend = routes::home_weekend(ctx, saturday, sunday).await?;
    if weekend.listed.days.is_empty() {
        return Some(Composed::NoGames);
    }
    let made = routes::make(ctx, &weekend.settings, weekend.listed.days).await?;
    let language = names::in_force(ctx);
    let texts = texts::of(language);
    let bytes = match made.picture {
        Ok(bytes) => bytes,
        Err(refused) => return Some(Composed::Held(refused)),
    };
    Some(Composed::Ready(Mail {
        to: Vec::new(),
        subject: template::subject(subject, saturday, sunday, language),
        text: format!("{}\n\n{}", texts.lead, made.text),
        attachments: vec![Attachment {
            name: format!("{}-{saturday}.png", texts.file_name),
            content_type: "image/png".to_string(),
            bytes,
        }],
    }))
}

/// The line that says why the mail has no picture, from the reason the
/// drawing gave.
pub(super) fn no_picture(texts: &Texts, refused: &Refusal) -> String {
    let game = refused.game.as_ref().map(|game| game.name.as_str());
    let why = match (refused.reason, game, refused.side) {
        ("no_background", _, _) => texts.no_background.to_string(),
        ("row_too_wide_for_area", Some(game), Some("home")) => (texts.home_too_wide)(game),
        ("row_too_wide_for_area", Some(game), _) => (texts.away_too_wide)(game),
        ("too_many_games_for_area", _, _) => texts.games_do_not_fit.to_string(),
        _ => texts.not_drawn.to_string(),
    };
    (texts.no_picture)(&why)
}
