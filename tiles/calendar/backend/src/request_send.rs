//! Send request: the requester's drafts are checked, mailed to the responsible
//! user in one mail, and become requests.

use std::collections::HashMap;

use skali_module_api::axum::http::StatusCode;
use skali_module_api::axum::response::{IntoResponse, Response};
use skali_module_api::axum::Json;
use skali_module_api::serde::Serialize;
use skali_module_api::serde_json::json;
use skali_module_api::sqlx;
use skali_module_api::{Ctx, ListedUser, MailError, MailToUser, Refused, UserId};

use crate::aside::Aside;
use crate::check::{self, Calendar, Colour, Sent, Time, Verdict};
use crate::events::Listed;
use crate::requests::{self, Asked, Error, Stored};
use crate::{game_changes, request_mail, zone};

/// Why a draft stops the sending.
#[derive(Debug, Serialize)]
#[serde(crate = "skali_module_api::serde", rename_all = "snake_case")]
enum Why {
    /// A suggestion of it is red.
    Clash,
    /// Its game is played, cancelled or no longer in the calendar.
    GameGone,
    /// A suggested day has passed.
    DatePast,
    /// The requester is no longer a coach of its game.
    NotYours,
    /// Its game has an open request, or another of the drafts is of it.
    RequestOpen,
}

#[derive(Debug, Serialize)]
#[serde(crate = "skali_module_api::serde")]
struct Blocked {
    id: i64,
    game: Listed,
    why: Why,
    /// Of each suggestion, where the draft clashes.
    verdicts: Vec<Verdict>,
}

/// A draft that can be checked.
struct Ready {
    draft: Stored,
    asked: Asked,
}

/// Why nothing was sent.
enum Unsent {
    Request(Error),
    NothingToSend,
    NoResponsible,
    /// The responsible user can no longer get requests.
    Unavailable,
    Blocked(Vec<Blocked>),
    MailFailed,
    Other(Response),
}

impl From<Error> for Unsent {
    fn from(error: Error) -> Self {
        Unsent::Request(error)
    }
}

impl From<sqlx::Error> for Unsent {
    fn from(error: sqlx::Error) -> Self {
        Unsent::Request(error.into())
    }
}

impl IntoResponse for Unsent {
    fn into_response(self) -> Response {
        let (status, reason) = match self {
            Unsent::Request(error) => return error.into_response(),
            Unsent::Other(response) => return response,
            Unsent::NothingToSend => (StatusCode::BAD_REQUEST, "nothing_to_send"),
            Unsent::NoResponsible => (StatusCode::CONFLICT, "no_responsible"),
            Unsent::Unavailable => (StatusCode::CONFLICT, "responsible_unavailable"),
            Unsent::MailFailed => (StatusCode::BAD_GATEWAY, "mail_failed"),
            // An answer, not a refusal: it says which drafts to change
            Unsent::Blocked(drafts) => {
                return Json(json!({ "blocked": drafts })).into_response();
            }
        };
        (status, Json(json!({ "reason": reason }))).into_response()
    }
}

/// The one the requests are mailed to.
async fn responsible(ctx: &Ctx) -> Result<ListedUser, Unsent> {
    let settings = game_changes::settings(ctx.db()).await?;
    let id = settings.responsible.ok_or(Unsent::NoResponsible)?;
    let eligible = game_changes::eligible(ctx).await.map_err(Unsent::Other)?;
    eligible
        .into_iter()
        .find(|user| user.id == id)
        .ok_or(Unsent::Unavailable)
}

/// The responsible user, where there is one who can get mail.
pub(crate) async fn recipient(ctx: &Ctx) -> Option<ListedUser> {
    responsible(ctx).await.ok()
}

/// Checks each draft against the calendar, the sent requests and the other
/// drafts. Gives the verdicts of each, or every draft that stops the sending.
async fn checked(ctx: &Ctx, drafts: Vec<Stored>) -> Result<Vec<(Ready, Vec<Verdict>)>, Unsent> {
    let today = zone::today(ctx);
    let mut ready = Vec::new();
    let mut blocked = Vec::new();
    let block = |draft: Stored, why| Blocked {
        id: draft.id,
        game: draft.game,
        why,
        verdicts: Vec::new(),
    };
    for draft in drafts {
        let asked = match requests::asked(ctx, draft.game.id).await {
            Ok(asked) => asked,
            Err(Error::GameUnknown | Error::GameNotAskable) => {
                blocked.push(block(draft, Why::GameGone));
                continue;
            }
            Err(Error::Refused(Refused::Forbidden)) => {
                blocked.push(block(draft, Why::NotYours));
                continue;
            }
            Err(error) => return Err(error.into()),
        };
        // The two entries of an internal game are one game
        let again = ready.iter().any(|one: &Ready| {
            check::twins(&asked.game, &asked.coming).any(|twin| twin.id == one.draft.game.id)
        });
        if again || requests::open(ctx, &asked.game, &asked.coming).await? {
            blocked.push(block(draft, Why::RequestOpen));
            continue;
        }
        if draft.suggestions.iter().any(|time| time.date < today) {
            blocked.push(block(draft, Why::DatePast));
            continue;
        }
        ready.push(Ready { draft, asked });
    }

    let margin = game_changes::settings(ctx.db()).await?.margin;
    let aside = Aside::load(ctx.db()).await?;
    let mut verdicts = Vec::new();
    for one in &ready {
        let mut sent = requests::sent(ctx).await?;
        sent.extend(
            ready
                .iter()
                .filter(|other| other.draft.id != one.draft.id)
                .map(|other| Sent {
                    game: check::copy(&other.asked.game),
                    time: Time::Drafted(other.draft.suggestions.clone()),
                }),
        );
        let calendar = Calendar {
            coming: &one.asked.coming,
            sent: &sent,
            teams: &one.asked.teams,
            timezone: zone::of(ctx),
            margin,
            aside: &aside,
        };
        let of_one: Vec<Verdict> = one
            .draft
            .suggestions
            .iter()
            .map(|time| check::check(time, &one.asked.game, &calendar))
            .collect();
        verdicts.push(of_one);
    }

    let mut passed = Vec::new();
    for (one, verdicts) in ready.into_iter().zip(verdicts) {
        if verdicts.iter().any(|verdict| verdict.colour == Colour::Red) {
            blocked.push(Blocked {
                verdicts,
                ..block(one.draft, Why::Clash)
            });
        } else {
            passed.push((one, verdicts));
        }
    }
    if blocked.is_empty() {
        Ok(passed)
    } else {
        blocked.sort_by_key(|draft| (draft.game.starts_at, draft.id));
        Err(Unsent::Blocked(blocked))
    }
}

/// The mail to the responsible user about these drafts.
async fn mail(
    ctx: &Ctx,
    requester: UserId,
    to: UserId,
    drafts: &[(Ready, Vec<Verdict>)],
) -> Result<MailToUser, Unsent> {
    let names: HashMap<UserId, String> = ctx.display_names(&[requester]).await?;
    let margin = game_changes::settings(ctx.db()).await?.margin;
    let aside = Aside::load(ctx.db()).await?;
    let games: Vec<request_mail::Game> = drafts
        .iter()
        .map(|(ready, verdicts)| request_mail::Game {
            game: &ready.asked.game,
            coming: &ready.asked.coming,
            teams: &ready.asked.teams,
            margin,
            aside: &aside,
            suggestions: &ready.draft.suggestions,
            verdicts,
            comment: &ready.draft.comment,
        })
        .collect();
    let requester = names
        .get(&requester)
        .map(String::as_str)
        .unwrap_or_default();
    let (subject, text) = request_mail::write(ctx, requester, &games);
    Ok(MailToUser {
        to,
        subject,
        text,
        attachments: Vec::new(),
    })
}

/// Sends the mail. The error names no address, so it can be logged.
pub(crate) async fn deliver(ctx: &Ctx, mail: MailToUser) -> Result<(), MailError> {
    let sent = ctx
        .mail()
        .reply_to_actor()
        .send_to_users(vec![mail])
        .await?;
    sent.into_iter().try_for_each(|(_, result)| result)
}

/// How many requests were sent, and to whom.
struct Done {
    requests: usize,
    to: String,
}

async fn send_drafts(ctx: &Ctx) -> Result<Done, Unsent> {
    let requester = requests::caller(ctx)?.id;
    let mut tx = ctx.db().begin().await?;
    // Held until the mail has gone, so that the drafts are sent once
    let locked: Vec<i64> = sqlx::query_scalar(
        "SELECT id FROM calendar.request
         WHERE requester = $1 AND state = 'draft' ORDER BY id FOR UPDATE",
    )
    .bind(requester)
    .fetch_all(&mut *tx)
    .await?;
    if locked.is_empty() {
        return Err(Unsent::NothingToSend);
    }
    // One sending at a time, so that a game gets one open request
    sqlx::query("SELECT pg_advisory_xact_lock(hashtext('calendar.request.send'))")
        .execute(&mut *tx)
        .await?;
    let to = responsible(ctx).await?;
    let mut drafts = requests::requests(ctx, &["draft"], Some(requester)).await?;
    drafts.retain(|draft| locked.contains(&draft.id));
    let drafts = checked(ctx, drafts).await?;
    let mail = mail(ctx, requester, to.id, &drafts).await?;
    if let Err(error) = deliver(ctx, mail).await {
        tracing::warn!(%error, "a request for new times was not mailed");
        return Err(Unsent::MailFailed);
    }
    let ids: Vec<i64> = drafts.iter().map(|(ready, _)| ready.draft.id).collect();
    sqlx::query("UPDATE calendar.request SET state = 'requested' WHERE id = ANY($1)")
        .bind(&ids)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    let details = json!({ "requests": ids, "count": ids.len() });
    // The mail has gone: saying that it was not sent would have it sent again
    if let Err(error) = ctx.audit("calendar.request.sent", None, details).await {
        tracing::error!(
            ?error,
            "a sent request for new times is not in the audit log"
        );
    }
    Ok(Done {
        requests: ids.len(),
        to: to.name,
    })
}

/// `POST /games/requests/send`.
pub async fn send(ctx: Ctx) -> Response {
    match send_drafts(&ctx).await {
        Ok(Done { requests, to }) => {
            Json(json!({ "requests": requests, "to": to })).into_response()
        }
        Err(unsent) => unsent.into_response(),
    }
}
