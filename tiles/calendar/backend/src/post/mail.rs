//! The weekly mail of the weekend post, which the tick sends.

use chrono::{DateTime, NaiveDate, Utc};
use skali_module_api::sqlx::{self, PgConnection};
use skali_module_api::{Ctx, Mail};

use super::{mail_recipients, mail_settings, weekend};
use crate::zone;

/// Sends the post of the first weekend after the mail's last weekday, by the
/// club's dates, until that weekend has started.
pub async fn scheduled(ctx: &Ctx, now: DateTime<Utc>) -> Result<(), sqlx::Error> {
    let settings = mail_settings::load(ctx.db()).await?;
    if !settings.enabled {
        return Ok(());
    }
    let today = now.with_timezone(&zone::of(ctx)).date_naive();
    let sending_day = weekend::last(settings.weekday, today);
    let (saturday, _) = weekend::after(sending_day);
    if today >= saturday {
        return Ok(());
    }
    // Committed only when the mail is ready, so that a weekend whose mail
    // could not be made is left to the next tick
    let mut claim = ctx.db().begin().await?;
    if !claimed(&mut claim, saturday).await? {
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
    claim.commit().await?;
    if let Err(error) = ctx.mail().send(mail).await {
        tracing::warn!(%error, "the weekend post was not mailed");
    }
    Ok(())
}

/// Records that the weekend is mailed; false when it already is. Another tick
/// that claims it waits until this one commits or gives up.
async fn claimed(db: &mut PgConnection, saturday: NaiveDate) -> Result<bool, sqlx::Error> {
    let claimed = sqlx::query(
        "INSERT INTO calendar.post_sending (saturday) VALUES ($1) ON CONFLICT DO NOTHING",
    )
    .bind(saturday)
    .execute(db)
    .await?;
    Ok(claimed.rows_affected() > 0)
}
