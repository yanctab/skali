//! The weekly mail of the weekend post, which the tick sends.

use chrono::{DateTime, Utc};
use skali_module_api::{sqlx, Ctx, Mail};

use super::{mail_recipients, mail_settings, weekend};
use crate::zone;

/// Sends the post of the first weekend after the mail's last weekday, by the
/// club's dates, until that weekend has started.
pub async fn scheduled(ctx: &Ctx, now: DateTime<Utc>) -> Result<(), sqlx::Error> {
    let settings = mail_settings::load(ctx.db()).await?;
    let today = now.with_timezone(&zone::of(ctx)).date_naive();
    let sending_day = weekend::last(settings.weekday, today);
    let (saturday, _) = weekend::after(sending_day);
    if today >= saturday {
        return Ok(());
    }
    let recipients = mail_recipients::list(ctx.db()).await?;
    let mail = Mail {
        to: recipients
            .into_iter()
            .map(|recipient| recipient.address)
            .collect(),
        subject: String::new(),
        text: String::new(),
        attachments: Vec::new(),
    };
    if let Err(error) = ctx.mail().send(mail).await {
        tracing::warn!(%error, "the weekend post was not mailed");
    }
    Ok(())
}
