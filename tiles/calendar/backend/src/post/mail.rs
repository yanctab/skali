//! The weekly mail of the weekend post, which the tick sends.

use chrono::{DateTime, NaiveDate, Utc};
use skali_module_api::sqlx::{self, PgConnection};
use skali_module_api::{Attachment, Ctx, Mail};

use super::{mail_recipients, mail_settings, routes, template, weekend};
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
    if !claimed(&mut claim, saturday).await.map_err(failed)? {
        return Ok(());
    }
    let mut mail = compose(ctx, &settings.subject_template, saturday, sunday)
        .await
        .ok_or("could not make the weekend post")?;
    let recipients = mail_recipients::list(ctx.db()).await.map_err(failed)?;
    mail.to = recipients
        .into_iter()
        .map(|recipient| recipient.address)
        .collect();
    claim.commit().await.map_err(failed)?;
    if let Err(error) = ctx.mail().send(mail).await {
        tracing::warn!(%error, "the weekend post was not mailed");
    }
    Ok(())
}

/// The mail of a weekend, to nobody yet: every home game of it in the post.
async fn compose(ctx: &Ctx, subject: &str, saturday: NaiveDate, sunday: NaiveDate) -> Option<Mail> {
    let weekend = routes::home_weekend(ctx, saturday, sunday).await?;
    let made = routes::make(ctx, &weekend.settings, weekend.listed.days).await?;
    let attachments = made.picture.ok().map(|bytes| Attachment {
        name: format!("hemmamatcher-{saturday}.png"),
        content_type: "image/png".to_string(),
        bytes,
    });
    Some(Mail {
        to: Vec::new(),
        subject: template::subject(subject, saturday, sunday),
        text: format!("{LEAD}\n\n{}", made.text),
        attachments: attachments.into_iter().collect(),
    })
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
