//! The weekend post: next weekend's home matches and cups, made ready to post (ADR 0024).

pub(crate) mod api;
mod auto;
mod checks;
pub(crate) mod cli;
mod hand;
mod held;
pub(crate) mod image;
mod layout;
mod look;
pub(crate) mod mail;
pub(crate) mod mail_recipients;
pub(crate) mod mail_routes;
mod mail_sendings;
mod mail_settings;
pub(crate) mod names;
pub(crate) mod note;
mod render;
pub(crate) mod routes;
pub(crate) mod rows;
mod sample;
mod saved;
pub(crate) mod send_routes;
pub(crate) mod settings;
mod template;
mod texts;
mod weekend;

use chrono::{NaiveDate, NaiveTime, Utc};
use chrono_tz::Tz;
use skali_module_api::axum::response::{IntoResponse, Response};
use skali_module_api::axum::Json;
use skali_module_api::serde_json::json;
use skali_module_api::{sqlx, Ctx};

use crate::events::{self, Filter, Listed};
use crate::source::Kind;
use crate::zone;

/// The weekend of `date`, or without one next weekend, by the club's dates.
pub(crate) fn weekend_of(ctx: &Ctx, date: Option<NaiveDate>) -> (NaiveDate, NaiveDate) {
    match date {
        // The weekend of the week of that date, whatever the timezone
        Some(date) => weekend::next(date.and_time(NaiveTime::MIN).and_utc(), Tz::UTC),
        None => weekend::next(Utc::now(), zone::of(ctx)),
    }
}

/// The matches and cups of a period, both days included, wherever they are
/// from: those of the feed and those added by hand.
pub(crate) async fn games(
    ctx: &Ctx,
    from: NaiveDate,
    to: NaiveDate,
) -> Result<Vec<Listed>, sqlx::Error> {
    let filter = Filter {
        teams: Vec::new(),
        club: true,
        kinds: Some(vec![Kind::Match, Kind::Cup]),
        origin: None,
        status: None,
        from: Some(from),
        to: Some(to),
        before: None,
        limit: None,
        offset: 0,
        ids: None,
    };
    Ok(events::list(ctx, &filter).await?.events)
}

/// `GET /weekend-post/weekend`: the two days of next weekend, and whether the
/// caller may mail the post, so that the page asks for no more than that.
pub async fn weekend(ctx: Ctx) -> Response {
    let (saturday, sunday) = weekend_of(&ctx, None);
    let may_send = ctx.authorize("post.send", None).await.is_ok();
    Json(json!({ "saturday": saturday, "sunday": sunday, "may_send": may_send })).into_response()
}
