//! The weekend post mailed by hand from its tile: the mail as it will arrive,
//! and its sending.

use std::collections::HashMap;
use std::future::Future;

use chrono::{DateTime, NaiveDate, Utc};
use skali_module_api::axum::http::StatusCode;
use skali_module_api::serde::Deserialize;
use skali_module_api::serde_json::json;
use skali_module_api::{sqlx, Attachment, Ctx, Mail, Sender, Sent, UserId};

use super::checks::{self, Check, Facts, SentAlready};
use super::mail::{self, Saw, SentNow, ToAll};
use super::mail_recipients::List;
use super::routes::{self, Refusal};
use super::rows::Names;
use super::texts::Texts;
use super::{image, mail_recipients, mail_sendings, mail_settings, names, template, texts};

/// The most characters the edited text has.
pub const TEXT_MOST: usize = 5000;

/// The post as the sender has set it up on the page.
#[derive(Deserialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Asked {
    /// The ticked rows.
    pub rows: Vec<String>,
    /// Shorter names for some of them, for this post only.
    #[serde(default)]
    pub names: HashMap<String, Names>,
    /// The post text as the sender has edited it; the written one without.
    pub text: Option<String>,
}

/// A send to everyone: the post, and what the sender saw of the weekend.
#[derive(Deserialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct ToEveryone {
    #[serde(flatten)]
    pub asked: Asked,
    #[serde(flatten)]
    pub saw: Saw,
}

/// Why nothing was previewed or sent.
pub enum Stop {
    /// What was asked does not fit: the status and reason to answer, and the
    /// row it is about.
    Refused(StatusCode, &'static str, Option<String>),
    Failed,
}

/// The mail as it will arrive, and what there is to say about it.
pub struct Draft {
    pub saturday: NaiveDate,
    pub sunday: NaiveDate,
    pub from: Option<String>,
    pub recipients: Vec<mail_recipients::Recipient>,
    /// To nobody yet.
    pub mail: Mail,
    /// When the weekend's post went out already.
    pub sent_at: Option<DateTime<Utc>>,
    pub refused: Option<Refusal>,
    pub checks: Vec<Check>,
    /// How many names of the post are shorter ones.
    pub names_changed: usize,
    /// The texts of the language the mail is written in.
    texts: &'static Texts,
}

impl Draft {
    /// The line of the mail that says why it has no picture.
    pub fn no_picture_line(&self) -> Option<String> {
        self.refused
            .as_ref()
            .map(|refused| mail::no_picture(self.texts, refused.reason))
    }
}

fn failed<E>(_: E) -> Stop {
    Stop::Failed
}

/// The mail of the page's weekend, as asked.
pub async fn draft(ctx: &Ctx, asked: Asked) -> Result<Draft, Stop> {
    let long = |text: &String| text.chars().count() > TEXT_MOST;
    if asked.text.as_ref().is_some_and(long) {
        return Err(Stop::Refused(
            StatusCode::BAD_REQUEST,
            "text_too_long",
            None,
        ));
    }
    let language = names::in_force(ctx);
    let texts = texts::of(language);
    let settings = mail_settings::load(ctx.db(), language)
        .await
        .map_err(failed)?;
    let weekend = routes::next_weekend(ctx).await.ok_or(Stop::Failed)?;
    let (saturday, sunday) = (weekend.saturday, weekend.sunday);
    let home_games = !weekend.listed.days.is_empty();
    let (days, names_changed) = routes::ticked_days(weekend.listed.days, &asked.rows, &asked.names)
        .map_err(|(status, reason, row)| Stop::Refused(status, reason, row))?;
    let rows = !days.is_empty();
    let background = image::background(ctx.db()).await.map_err(failed)?.is_some();
    let made = routes::make(ctx, &weekend.settings, days)
        .await
        .ok_or(Stop::Failed)?;
    let (picture, refused) = match made.picture {
        // There is nothing to draw without a row
        _ if !rows => (None, (!background).then(|| "no_background".into())),
        Ok(bytes) => (Some(bytes), None),
        Err(refused) => (None, Some(refused)),
    };
    let recipients = mail_recipients::list(ctx.db(), List::Recipients)
        .await
        .map_err(failed)?;
    let sending = mail_sendings::state(ctx.db(), saturday)
        .await
        .map_err(failed)?;
    let sent = match sending.sent_at {
        Some(at) => Some(SentAlready {
            at,
            by: name_of(ctx, sending.sent_by).await.map_err(failed)?,
            reached: sending.reached,
        }),
        None => None,
    };
    let checks = checks::list(Facts {
        mail: ctx.mail().state().await.map_err(failed)?,
        recipients: recipients.len(),
        home_games,
        rows,
        background,
        refused: refused.as_ref(),
        sent,
    });
    let mut draft = Draft {
        saturday,
        sunday,
        from: ctx.mail().sender().await.map_err(failed)?.map(written_from),
        recipients,
        mail: Mail {
            to: Vec::new(),
            subject: template::subject(&settings.subject_template, saturday, sunday, language),
            text: String::new(),
            attachments: picture
                .map(|bytes| Attachment {
                    name: format!("{}-{saturday}.png", texts.file_name),
                    content_type: "image/png".to_string(),
                    bytes,
                })
                .into_iter()
                .collect(),
        },
        refused,
        checks,
        sent_at: sending.sent_at,
        names_changed,
        texts,
    };
    let text = asked.text.unwrap_or(made.text);
    draft.mail.text = match draft.no_picture_line() {
        None => format!("{}\n\n{text}", texts.lead),
        Some(line) => format!("{}\n\n{line}\n\n{text}", texts.lead),
    };
    Ok(draft)
}

/// The sender as a mail program shows it: the name, when there is one, with
/// the address.
fn written_from(sender: Sender) -> String {
    match sender.name {
        Some(name) => format!("{name} <{}>", sender.address),
        None => sender.address,
    }
}

/// The display name of the user with this id.
async fn name_of(ctx: &Ctx, id: Option<UserId>) -> Result<Option<String>, sqlx::Error> {
    let Some(id) = id else {
        return Ok(None);
    };
    Ok(ctx.display_names(&[id]).await?.remove(&id))
}

/// Refuses a draft that a check stops.
pub fn check(draft: &Draft, to_everyone: bool) -> Result<(), Stop> {
    match checks::blocking(&draft.checks, to_everyone) {
        Some(code) => Err(Stop::Refused(StatusCode::CONFLICT, code, None)),
        None => Ok(()),
    }
}

/// Sends the draft to the caller's own address only. It is not recorded as
/// the weekend's sending.
pub async fn send_to_me<F>(
    ctx: &Ctx,
    draft: Draft,
    send: impl FnOnce(Mail) -> F,
) -> Result<SentNow, Stop>
where
    F: Future<Output = Sent>,
{
    let own = ctx.actor().user().map(|user| user.email.clone());
    check(&draft, false)?;
    let sent = mail::send_to(draft.mail, &[0], vec![own.ok_or(Stop::Failed)?], send).await;
    ctx.audit("calendar.weekend_post.sent_to_me", None, json!({}))
        .await
        .map_err(failed)?;
    Ok(sent)
}

/// Sends the draft to the whole list, as the weekend's sending. `saw` is what
/// the sender saw of the weekend.
pub async fn send_to_all<F>(
    ctx: &Ctx,
    draft: Draft,
    saw: Saw,
    send: impl FnOnce(Mail) -> F,
) -> Result<SentNow, Stop>
where
    F: Future<Output = Sent>,
{
    if draft.saturday != saw.saturday {
        return Err(Stop::Refused(StatusCode::CONFLICT, "weekend_changed", None));
    }
    check(&draft, true)?;
    let (ids, addresses): (Vec<i64>, Vec<String>) = draft
        .recipients
        .into_iter()
        .map(|recipient| (recipient.id, recipient.address))
        .unzip();
    let again = saw.sent_at.is_some();
    let sent = mail::send_as_weekends(
        ctx,
        draft.saturday,
        saw.sent_at,
        draft.mail,
        &ids,
        addresses,
        send,
    )
    .await
    .map_err(failed)?;
    match sent {
        ToAll::Refused(why) => Err(Stop::Refused(StatusCode::CONFLICT, why, None)),
        ToAll::Sent(sent) => {
            let missed = sent.addresses.iter().filter(|(_, why)| why.is_some());
            let (recipients, missed) = (sent.addresses.len(), missed.count());
            mail::audit_to_everyone(ctx, recipients, missed, again, draft.names_changed)
                .await
                .map_err(failed)?;
            Ok(sent)
        }
    }
}
