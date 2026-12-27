//! The mail of the weekend post: weekly by the tick, or at once when asked.

use std::future::Future;

use chrono::{DateTime, Days, NaiveDate, Utc};
use skali_module_api::serde::{Deserialize, Serialize};
use skali_module_api::serde_json::json;
use skali_module_api::sqlx;
use skali_module_api::{Attachment, Ctx, Mail, Sent};

use super::mail_sendings::{self, Outcome};
use super::{mail_recipients, mail_settings, routes, template, weekend};
use crate::zone;

/// The line of the mail before the post text.
pub(super) const LEAD: &str = "Här är veckans inlägg om hemmamatcherna.";

/// Sends the post of the first weekend after the mail's last weekday, by the
/// club's dates, until that weekend has started. A mail that was not sent is
/// recorded and logged; an error is a post that could not be made or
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
    let settings = mail_settings::load(ctx.db()).await.map_err(failed)?;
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
    let Some(mut mail) = composed else {
        let outcome = unsent("no_games", before.reached);
        mail_sendings::finish(&mut *claim, saturday, outcome)
            .await
            .map_err(failed)?;
        return claim.commit().await.map_err(failed);
    };
    let mut recipients = mail_recipients::list(ctx.db()).await.map_err(failed)?;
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

/// The weekend whose post a send-now sends at `now`, by the club's dates:
/// the one the weekly mail sends that day or, if it sends none then, the one
/// it sends next. On a Saturday or Sunday it is next weekend, not the one
/// under way, whether or not the weekly mail is on.
fn mail_weekend(ctx: &Ctx, weekday: i16, now: DateTime<Utc>) -> (NaiveDate, NaiveDate) {
    let today = now.with_timezone(&zone::of(ctx)).date_naive();
    // The mail's weekday comes within a week, and on it the mail sends one
    (0..7)
        .find_map(|ahead| weekly(weekday, today + Days::new(ahead)))
        .unwrap_or_else(|| weekend::after(today))
}

/// A send-now: how it went, and for each address it was sent to why that one
/// got nothing, when it did not.
pub struct SentNow {
    pub outcome: Outcome,
    pub addresses: Vec<(String, Option<String>)>,
}

/// Sends the post of the weekend the weekly mail sends next now, to the
/// address `to` or without one to the list, whether or not the weekly mail
/// is on. It is recorded as a send-now, never as the weekend's sending.
pub async fn send_now<F>(
    ctx: &Ctx,
    now: DateTime<Utc>,
    to: Option<String>,
    send: impl FnOnce(Mail) -> F,
) -> Result<SentNow, String>
where
    F: Future<Output = Sent>,
{
    let failed =
        |_: sqlx::Error| "could not mail the weekend post: the database failed".to_string();
    let settings = mail_settings::load(ctx.db()).await.map_err(failed)?;
    let (saturday, sunday) = mail_weekend(ctx, settings.weekday, now);
    let composed = compose(ctx, &settings.subject_template, saturday, sunday)
        .await
        .ok_or("could not make the weekend post")?;
    let now_sent = match composed {
        None => SentNow {
            outcome: unsent("no_games", Vec::new()),
            addresses: Vec::new(),
        },
        Some(mail) => match to {
            Some(address) => {
                // An address of its own has no id: 0 stands in and is not
                // recorded, so that no address stays in the history
                let mut sent = send_to(mail, &[0], vec![address], send).await;
                sent.outcome.reached.clear();
                sent.outcome.unreached.clear();
                sent
            }
            None => {
                let (ids, addresses): (Vec<i64>, Vec<String>) = mail_recipients::list(ctx.db())
                    .await
                    .map_err(failed)?
                    .into_iter()
                    .map(|recipient| (recipient.id, recipient.address))
                    .unzip();
                if ids.is_empty() {
                    SentNow {
                        outcome: unsent("no_recipients", Vec::new()),
                        addresses: Vec::new(),
                    }
                } else {
                    send_to(mail, &ids, addresses, send).await
                }
            }
        },
    };
    mail_sendings::record_now(ctx.db(), saturday, &now_sent.outcome)
        .await
        .map_err(failed)?;
    Ok(now_sent)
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

/// What "Send now to everyone" would do now, for its dialog.
#[derive(Serialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Coming {
    pub saturday: NaiveDate,
    pub sunday: NaiveDate,
    /// How many are on the list.
    pub recipients: usize,
    pub home_games: bool,
    /// When the post of this weekend went out, if it has.
    pub sent_at: Option<DateTime<Utc>>,
    pub under_way: bool,
}

/// The weekend the weekly mail sends next and what has been done about its
/// post.
pub async fn coming(ctx: &Ctx, now: DateTime<Utc>) -> Result<Coming, String> {
    let failed = |_: sqlx::Error| "could not read the sending: the database failed".to_string();
    let settings = mail_settings::load(ctx.db()).await.map_err(failed)?;
    let (saturday, sunday) = mail_weekend(ctx, settings.weekday, now);
    let games = routes::home_weekend(ctx, saturday, sunday)
        .await
        .ok_or("could not read the games")?;
    let recipients = mail_recipients::list(ctx.db()).await.map_err(failed)?;
    let mail_sendings::State {
        sent_at, under_way, ..
    } = mail_sendings::state(ctx.db(), saturday)
        .await
        .map_err(failed)?;
    Ok(Coming {
        saturday,
        sunday,
        recipients: recipients.len(),
        home_games: !games.listed.days.is_empty(),
        sent_at,
        under_way,
    })
}

/// What the dialog showed when it was confirmed.
#[derive(Clone, Deserialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Saw {
    pub saturday: NaiveDate,
    pub sent_at: Option<DateTime<Utc>>,
}

/// What a press of "Send to everyone" came to.
pub enum ToAll {
    /// What the dialog said no longer holds: why, and nothing was sent.
    Refused(&'static str),
    /// There was nothing to send, so nothing was sent or recorded: the tick
    /// decides about the weekend as before.
    Nothing(&'static str),
    Sent {
        outcome: Outcome,
        /// How many it was sent to, and how many of those got nothing.
        recipients: usize,
        failed: usize,
    },
}

/// Sends the post of the weekend the weekly mail sends next to the whole
/// list, as that weekend's sending: the tick does not send it again.
pub async fn send_to_all<F>(
    ctx: &Ctx,
    now: DateTime<Utc>,
    saw: Saw,
    send: impl FnOnce(Mail) -> F,
) -> Result<ToAll, String>
where
    F: Future<Output = Sent>,
{
    let failed =
        |_: sqlx::Error| "could not mail the weekend post: the database failed".to_string();
    let settings = mail_settings::load(ctx.db()).await.map_err(failed)?;
    let (saturday, sunday) = mail_weekend(ctx, settings.weekday, now);
    if saw.saturday != saturday {
        return Ok(ToAll::Refused("weekend_changed"));
    }
    let composed = compose(ctx, &settings.subject_template, saturday, sunday)
        .await
        .ok_or("could not make the weekend post")?;
    let Some(mail) = composed else {
        return Ok(ToAll::Nothing("no_games"));
    };
    let (ids, addresses): (Vec<i64>, Vec<String>) = mail_recipients::list(ctx.db())
        .await
        .map_err(failed)?
        .into_iter()
        .map(|recipient| (recipient.id, recipient.address))
        .unzip();
    if ids.is_empty() {
        return Ok(ToAll::Nothing("no_recipients"));
    }
    send_as_weekends(ctx, saturday, saw.sent_at, mail, &ids, addresses, send).await
}

/// Sends the mail to the recipients `ids` as the sending of the weekend that
/// starts on `saturday`, by the one acting. `seen` is when the sender saw that
/// it had gone out.
pub(super) async fn send_as_weekends<F>(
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
    let sent = send_to(mail, ids, addresses, send).await;
    let failures = sent
        .addresses
        .iter()
        .filter(|(_, why)| why.is_some())
        .count();
    let mut outcome = sent.outcome;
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
    Ok(ToAll::Sent {
        outcome,
        recipients: ids.len(),
        failed: failures,
    })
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
        Err(refused) => (format!("{LEAD}\n\n{}", no_picture(refused.reason)), None),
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
pub(super) fn no_picture(refused: &str) -> String {
    let why = match refused {
        "no_background" => "det finns ingen bakgrundsbild",
        "too_many_games_for_area" | "row_too_wide_for_area" => {
            "matcherna får inte plats i bildens textyta"
        }
        _ => "bilden gick inte att rita",
    };
    format!("Bilden kunde inte göras: {why}.")
}
