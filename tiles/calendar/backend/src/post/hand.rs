//! The weekend post mailed by hand from its tile: the mail as it will arrive,
//! and its sending.

use std::collections::HashMap;
use std::future::Future;

use chrono::NaiveDate;
use skali_module_api::axum::http::StatusCode;
use skali_module_api::serde::Deserialize;
use skali_module_api::{Attachment, Ctx, Mail, Sent};

use super::checks::{self, Check, Facts};
use super::mail::{self, SentNow};
use super::routes::{self, Refusal};
use super::rows::Names;
use super::{image, mail_recipients, mail_settings, template};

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

/// Why nothing was previewed or sent.
pub enum Stop {
    /// What was asked does not fit: the status and reason to answer.
    Refused(StatusCode, &'static str),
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
    pub refused: Option<Refusal>,
    pub checks: Vec<Check>,
}

impl Draft {
    /// The line of the mail that says why it has no picture.
    pub fn no_picture_line(&self) -> Option<String> {
        self.refused
            .as_ref()
            .map(|refused| mail::no_picture(refused.reason))
    }
}

fn failed<E>(_: E) -> Stop {
    Stop::Failed
}

/// The mail of the page's weekend, as asked.
pub async fn draft(ctx: &Ctx, asked: Asked) -> Result<Draft, Stop> {
    let settings = mail_settings::load(ctx.db()).await.map_err(failed)?;
    let weekend = routes::next_weekend(ctx).await.ok_or(Stop::Failed)?;
    let (saturday, sunday) = (weekend.saturday, weekend.sunday);
    let home_games = !weekend.listed.days.is_empty();
    let days = routes::ticked_days(weekend.listed.days, &asked.rows, &asked.names)
        .map_err(|(status, reason)| Stop::Refused(status, reason))?;
    let rows = !days.is_empty();
    let background = image::background(ctx.db())
        .await
        .map_err(failed)?
        .is_some();
    let made = routes::make(ctx, &weekend.settings, days)
        .await
        .ok_or(Stop::Failed)?;
    let (picture, refused) = match made.picture {
        // There is nothing to draw without a row
        _ if !rows => (None, (!background).then(|| "no_background".into())),
        Ok(bytes) => (Some(bytes), None),
        Err(refused) => (None, Some(refused)),
    };
    let recipients = mail_recipients::list(ctx.db()).await.map_err(failed)?;
    let checks = checks::list(Facts {
        mail: ctx.mail().state().await.map_err(failed)?,
        recipients: recipients.len(),
        home_games,
        rows,
        background,
        refused: refused.as_ref(),
    });
    let mut draft = Draft {
        saturday,
        sunday,
        from: ctx.mail().from_address().await.map_err(failed)?,
        recipients,
        mail: Mail {
            to: Vec::new(),
            subject: template::subject(&settings.subject_template, saturday, sunday),
            text: String::new(),
            attachments: picture
                .map(|bytes| Attachment {
                    name: format!("hemmamatcher-{saturday}.png"),
                    content_type: "image/png".to_string(),
                    bytes,
                })
                .into_iter()
                .collect(),
        },
        refused,
        checks,
    };
    let text = asked.text.unwrap_or(made.text);
    draft.mail.text = match draft.no_picture_line() {
        None => format!("{}\n\n{text}", mail::LEAD),
        Some(line) => format!("{}\n\n{line}\n\n{text}", mail::LEAD),
    };
    Ok(draft)
}

/// Sends the post to the caller's own address only.
pub async fn send_to_me<F>(
    ctx: &Ctx,
    asked: Asked,
    send: impl FnOnce(Mail) -> F,
) -> Result<SentNow, Stop>
where
    F: Future<Output = Sent>,
{
    let own = ctx.actor().user().map(|user| user.email.clone());
    let draft = draft(ctx, asked).await?;
    Ok(mail::send_to(draft.mail, &[0], vec![own.ok_or(Stop::Failed)?], send).await)
}

/// Sends the post to the whole list.
pub async fn send_to_all<F>(
    ctx: &Ctx,
    asked: Asked,
    send: impl FnOnce(Mail) -> F,
) -> Result<SentNow, Stop>
where
    F: Future<Output = Sent>,
{
    let draft = draft(ctx, asked).await?;
    let (ids, addresses): (Vec<i64>, Vec<String>) = draft
        .recipients
        .into_iter()
        .map(|recipient| (recipient.id, recipient.address))
        .unzip();
    Ok(mail::send_to(draft.mail, &ids, addresses, send).await)
}
