//! What the Weekend post tile says on its card (ADR 0034 §1).

use chrono::Utc;
use skali_module_api::{sqlx, Ctx, MailState, NoteTone, TileNote};

use super::mail_recipients::{self, List};
use super::{image, mail_sendings, names, routes, template, texts};
use crate::zone;

/// That the weekly mail is held; else the coming weekend and its number of home
/// games, that its post has been sent, or that something is not set up. It is about sending, so only one who
/// may send is told.
pub async fn note(ctx: Ctx) -> Option<TileNote> {
    ctx.authorize("post.send", None).await.ok()?;
    let language = names::in_force(&ctx);
    let texts = texts::of(language);
    let today = Utc::now().with_timezone(&zone::of(&ctx)).date_naive();
    if mail_sendings::held(ctx.db(), today, language)
        .await
        .ok()?
        .is_some()
    {
        return Some(TileNote {
            text: texts.held_note.to_string(),
            tone: NoteTone::Attention,
        });
    }
    let weekend = routes::next_weekend(&ctx).await?;
    let days = template::subject("{date}", weekend.saturday, weekend.sunday, language);
    let sending = mail_sendings::state(ctx.db(), weekend.saturday)
        .await
        .ok()?;
    let (text, tone) = if sending.sent_at.is_some() {
        ((texts.sent_for)(&days), NoteTone::Neutral)
    } else if set_up(&ctx, !weekend.settings.home_venues.is_empty())
        .await
        .ok()?
    {
        let listed = &weekend.listed.days;
        let games = listed.iter().map(|day| day.rows.len()).sum();
        ((texts.home_games)(&days, games), NoteTone::Neutral)
    } else {
        (texts.not_ready.to_string(), NoteTone::Attention)
    };
    Some(TileNote { text, tone })
}

/// Whether nothing that a post needs is missing. A test inbox is set up: the
/// page warns of it.
async fn set_up(ctx: &Ctx, venues: bool) -> Result<bool, sqlx::Error> {
    let mail = matches!(
        ctx.mail().state().await,
        Ok(MailState::Configured | MailState::TestInbox)
    );
    Ok(mail
        && venues
        && image::background(ctx.db()).await?.is_some()
        && !mail_recipients::list(ctx.db(), List::Recipients)
            .await?
            .is_empty())
}
