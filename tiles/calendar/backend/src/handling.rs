//! The sent requests for new times: who sees what of each, what the handler
//! does with one, and the requester's taking one back.
//!
//! The handler sees every request, a coach their own and those for the games
//! of the teams they coach, and anyone else only what is agreed: an accepted
//! request, with no name, suggestion or comment.

use chrono::{DateTime, TimeDelta, Utc};
use chrono_tz::Tz;
use skali_module_api::axum::extract::rejection::JsonRejection;
use skali_module_api::axum::extract::Path;
use skali_module_api::axum::http::StatusCode;
use skali_module_api::axum::response::{IntoResponse, Response};
use skali_module_api::axum::Json;
use skali_module_api::serde::{Deserialize, Serialize};
use skali_module_api::serde_json::json;
use skali_module_api::{sqlx, Ctx, MailToUser, UserId};

use crate::aside::Aside;
use crate::check::{self, Calendar, Verdict};
use crate::events::{self, Listed};
use crate::requests::{self, Error, Stored, Suggestion};
use crate::{game_changes, manual, pairs, request_mail, request_send, zone};

/// The states of a request that is sent.
pub(crate) const SENT: [&str; 4] = ["requested", "in_progress", "accepted", "declined"];

/// Whether the coaches have something to hear of the request: an answer since
/// it was last sent to them, or a change of its game that is to review. Not
/// once the game is played.
pub(crate) fn is_to_send(request: &Stored, game: &Listed) -> bool {
    let answered = request.state != "requested" && !request.coaches_sent;
    let changed = request.to_review && !request.review_sent;
    (answered || changed) && game.ends_at > Utc::now()
}

/// Whether the caller handles the requests.
pub(crate) async fn handles(ctx: &Ctx) -> bool {
    ctx.actor().user().is_some() && ctx.authorize("games.handle", None).await.is_ok()
}

/// What only those who may follow a request see of it.
#[derive(Debug, Serialize)]
#[serde(crate = "skali_module_api::serde")]
struct Details {
    /// The caller asked for it.
    mine: bool,
    /// Who asked for it.
    requester: String,
    suggestions: Vec<Suggestion>,
    comment: String,
    /// The handler's comment.
    answer: String,
    /// The time the handler suggests instead.
    offer: Option<Suggestion>,
}

/// What a sync did to the game of a request.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(crate = "skali_module_api::serde", rename_all = "snake_case")]
pub(crate) enum Review {
    Moved,
    Gone,
}

impl Review {
    /// Of a request that is to review, by whether the calendar has its game.
    pub(crate) fn of(to_review: bool, removed: bool) -> Option<Self> {
        to_review.then_some(match removed {
            true => Review::Gone,
            false => Review::Moved,
        })
    }
}

/// A sent request as the caller sees it.
#[derive(Debug, Serialize)]
#[serde(crate = "skali_module_api::serde")]
struct Shown {
    id: i64,
    /// As the calendar has it now, else as it was when it was asked for.
    game: Listed,
    /// The entries of the game: two of an internal one.
    games: Vec<i64>,
    state: String,
    agreed_at: Option<DateTime<Tz>>,
    /// The calendar no longer has the game.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    removed: bool,
    /// Of the handler: answered since it was last sent to the coaches.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    to_send: bool,
    /// Of the handler: what a sync did to the game, until they have seen it.
    #[serde(skip_serializing_if = "Option::is_none")]
    review: Option<Review>,
    #[serde(skip_serializing_if = "Option::is_none")]
    details: Option<Details>,
}

/// What the caller sees of the sent requests, and whether they follow any
/// team's: then other teams' are no requests of theirs.
struct Seen {
    requests: Vec<Shown>,
    follows: bool,
}

async fn seen(ctx: &Ctx) -> Result<Seen, Error> {
    let user = ctx.actor().user().map(|user| user.id);
    let handler = handles(ctx).await;
    let coached = match user {
        Some(user) => requests::coached(user, &pairs::paired_teams(ctx).await?),
        None => Vec::new(),
    };
    let coming = requests::coming(ctx).await?;
    let all = requests::requests(ctx, &SENT, None).await?;
    let asked_by: Vec<_> = all.iter().map(|request| request.requester).collect();
    let names = ctx.display_names(&asked_by).await?;
    let follows = !coached.is_empty() || all.iter().any(|one| Some(one.requester) == user);
    let timezone = zone::of(ctx);
    let mut shown = Vec::new();
    for request in all {
        let current = events::by_id(ctx, request.game.id).await?;
        let game = current
            .as_ref()
            .map_or(&request.game, |stored| &stored.event);
        let to_send = handler && is_to_send(&request, game);
        let Stored {
            id,
            requester,
            state,
            game: asked,
            agreed_at,
            comment,
            suggestions,
            answer,
            offer,
            to_review,
            ..
        } = request;
        let removed = current.is_none();
        let game = current.map_or(asked, |stored| stored.event);
        let entries: Vec<&Listed> = std::iter::once(&game)
            .chain(check::twins(&game, &coming))
            .collect();
        let full = user.is_some_and(|user| {
            handler
                || user == requester
                || entries.iter().any(|entry| coached.contains(&entry.team))
        });
        // Of a removed game there is nothing to tell the others about
        if !full && (state != "accepted" || removed) {
            continue;
        }
        let games = entries.iter().map(|entry| entry.id).collect();
        let review = Review::of(handler && to_review, removed);
        let details = full.then(|| Details {
            mine: user == Some(requester),
            requester: names
                .get(&requester)
                .map(ToString::to_string)
                .unwrap_or_default(),
            suggestions,
            comment,
            answer,
            offer,
        });
        shown.push(Shown {
            id,
            game,
            games,
            state,
            agreed_at: agreed_at.map(|at| at.with_timezone(&timezone)),
            removed,
            to_send,
            review,
            details,
        });
    }
    Ok(Seen {
        requests: shown,
        follows: handler || follows,
    })
}

/// The games that "Requests" lists on the Game schedule.
pub(crate) async fn listed(ctx: &Ctx) -> Result<Vec<i64>, Error> {
    let Seen { requests, follows } = seen(ctx).await?;
    Ok(requests
        .into_iter()
        .filter(|request| !follows || request.details.is_some())
        .flat_map(|request| request.games)
        .collect())
}

/// `GET /games/requests/sent`.
pub async fn read_sent(ctx: Ctx) -> Response {
    let read = seen(&ctx).await;
    let handles = handles(&ctx).await;
    requests::answered(read.map(|seen| json!({ "requests": seen.requests, "handles": handles })))
}

/// What the handler answers a request, each with a comment or none.
#[derive(Debug, Deserialize)]
#[serde(
    crate = "skali_module_api::serde",
    tag = "state",
    rename_all = "snake_case"
)]
pub enum Answer {
    InProgress {
        #[serde(default)]
        comment: String,
    },
    /// With the agreed start, a local time as `2027-08-16T18:00`.
    Accepted {
        starts_at: String,
        #[serde(default)]
        comment: String,
    },
    /// With a new suggestion the request is in progress again.
    Declined {
        #[serde(default)]
        suggestion: Option<Suggestion>,
        #[serde(default)]
        comment: String,
    },
}

/// The agreed start as it is written, which is not before today.
fn agreed(ctx: &Ctx, written: &str) -> Result<DateTime<Tz>, Error> {
    let at = manual::time(written, zone::of(ctx)).map_err(|_| Error::TimeInvalid)?;
    if at.date_naive() < zone::today(ctx) {
        return Err(Error::DatePast);
    }
    Ok(at)
}

/// The request with that id, if it is sent.
async fn one(ctx: &Ctx, id: i64) -> Result<Stored, Error> {
    let all = requests::requests(ctx, &SENT, None).await?;
    all.into_iter()
        .find(|request| request.id == id)
        .ok_or(Error::RequestUnknown)
}

/// Moves the game of the request to `to`, if it was added by hand: an imported
/// one is moved where it comes from. An internal game has two entries.
async fn move_game(ctx: &Ctx, request: &Stored, to: DateTime<Utc>) -> Result<(), Error> {
    let Some(current) = events::by_id(ctx, request.game.id).await? else {
        return Ok(());
    };
    if current.event.origin != "manual" {
        return Ok(());
    }
    let coming = requests::coming(ctx).await?;
    let entries: Vec<i64> = std::iter::once(&current.event)
        .chain(check::twins(&current.event, &coming))
        .filter(|entry| entry.origin == "manual")
        .map(|entry| entry.id)
        .collect();
    for entry in entries {
        let to = to.with_timezone(&zone::of(ctx));
        manual::move_event(ctx, entry, to)
            .await
            .map_err(|_| Error::Database)?;
    }
    Ok(())
}

/// Takes the handler's answer. In progress and an answer to it are of a request
/// that is requested or in progress; an accepted one can be accepted again or
/// declined, and a declined one is left as it is.
async fn set_state(ctx: &Ctx, id: i64, answer: Answer) -> Result<(), Error> {
    let (state, agreed_at, offer, comment) = match answer {
        Answer::InProgress { comment } => ("in_progress", None, None, comment),
        Answer::Accepted { starts_at, comment } => {
            let at = agreed(ctx, &starts_at)?.with_timezone(&Utc);
            ("accepted", Some(at), None, comment)
        }
        Answer::Declined {
            suggestion: None,
            comment,
        } => ("declined", None, None, comment),
        Answer::Declined {
            suggestion: Some(offer),
            comment,
        } => {
            requests::valid(&[offer], zone::today(ctx))?;
            ("in_progress", None, Some(offer), comment)
        }
    };
    let comment = comment.trim();
    if comment.chars().count() > requests::COMMENT {
        return Err(Error::CommentTooLong);
    }

    let mut tx = ctx.db().begin().await?;
    // Held so that the requester does not take it back meanwhile
    let was: String = sqlx::query_scalar(
        "SELECT state FROM calendar.request
         WHERE id = $1 AND state <> 'draft' AND closed_at IS NULL FOR UPDATE",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Error::RequestUnknown)?;
    // Of an accepted one, a decline with a new suggestion is in progress
    let in_progress_only = state == "in_progress" && offer.is_none();
    if was == "declined" || (was == "accepted" && in_progress_only) {
        return Err(Error::RequestClosed);
    }
    let request = one(ctx, id).await?;
    // A new suggestion stays while the request is only put in progress
    let offer = match (state, offer) {
        ("in_progress", None) => request.offer,
        (_, offer) => offer,
    };
    sqlx::query(
        "UPDATE calendar.request SET state = $2, agreed_at = $3, answer = $4,
             offer_day = $5, offer_earliest = $6, offer_latest = $7,
             coaches_sent = false
         WHERE id = $1",
    )
    .bind(id)
    .bind(state)
    .bind(agreed_at)
    .bind(comment)
    .bind(offer.map(|offer| offer.date))
    .bind(offer.and_then(|offer| offer.from))
    .bind(offer.and_then(|offer| offer.to))
    .execute(&mut *tx)
    .await?;
    sqlx::query("DELETE FROM calendar.request_told WHERE request_id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    match agreed_at {
        Some(at) => move_game(ctx, &request, at).await?,
        // Back to where it was asked from
        None if was == "accepted" => {
            move_game(ctx, &request, request.game.starts_at.with_timezone(&Utc)).await?
        }
        None => {}
    }
    tx.commit().await?;
    let details = json!({ "request": id, "state": state });
    if let Err(error) = ctx.audit("calendar.request.state_set", None, details).await {
        tracing::error!(?error, "the answer to a request is not in the audit log");
    }
    Ok(())
}

/// `POST /games/requests/{id}/state`.
pub async fn put_state(
    ctx: Ctx,
    Path(id): Path<i64>,
    body: Result<Json<Answer>, JsonRejection>,
) -> Response {
    let done = match body {
        Ok(Json(answer)) => set_state(&ctx, id, answer).await,
        Err(_) => Err(Error::SuggestionsInvalid),
    };
    match done {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(error) => error.into_response(),
    }
}

/// An exact time to agree to.
#[derive(Debug, Deserialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Exact {
    starts_at: String,
}

/// What the clash rules say of the game at that start. A warning only: the
/// handler may agree to it whatever it says.
async fn verdict(ctx: &Ctx, id: i64, exact: Exact) -> Result<Verdict, Error> {
    let at = agreed(ctx, &exact.starts_at)?;
    let request = one(ctx, id).await?;
    let game = match events::by_id(ctx, request.game.id).await? {
        Some(current) => current.event,
        None => request.game,
    };
    let gathering: TimeDelta = game.starts_at - game.gathers_at;
    let suggestion = Suggestion {
        date: at.date_naive(),
        from: Some((at - gathering).time()),
        to: None,
    };
    let coming = requests::coming(ctx).await?;
    let sent = requests::sent(ctx).await?;
    // The handler's and the requester's own links are theirs alone
    let teams = pairs::paired_teams(ctx).await?;
    let calendar = Calendar {
        coming: &coming,
        sent: &sent,
        teams: &teams,
        timezone: zone::of(ctx),
        margin: game_changes::settings(ctx.db()).await?.margin,
        aside: &Aside::load(ctx.db()).await?,
    };
    Ok(check::check(&suggestion, &game, &calendar))
}

/// `POST /games/requests/{id}/check`.
pub async fn check_time(
    ctx: Ctx,
    Path(id): Path<i64>,
    body: Result<Json<Exact>, JsonRejection>,
) -> Response {
    let checked = match body {
        Ok(Json(exact)) => verdict(&ctx, id, exact).await,
        Err(_) => Err(Error::TimeInvalid),
    };
    requests::answered(checked.map(|verdict| json!({ "verdict": verdict })))
}

/// Mails the responsible user that the request is taken back; false when there
/// is none who can get mail, or the mail fails.
async fn tell_taken_back(ctx: &Ctx, requester: UserId, game: &Listed) -> bool {
    // What kept it from being sent is told by the answer alone
    let Some(to) = request_send::recipient(ctx).await else {
        return false;
    };
    let names = ctx.display_names(&[requester]).await.unwrap_or_default();
    let name = names.get(&requester).map(ToString::to_string);
    let (subject, text) = request_mail::taken_back(ctx, &name.unwrap_or_default(), game);
    let mail = MailToUser {
        to: to.id,
        subject,
        text,
        attachments: Vec::new(),
    };
    match request_send::deliver(ctx, mail).await {
        Ok(()) => true,
        Err(error) => {
            tracing::warn!(%error, "a taken back request was not mailed");
            false
        }
    }
}

/// Deletes the caller's own request that is requested or in progress, and says
/// whether the responsible user got mail about it.
async fn remove(ctx: &Ctx, id: i64) -> Result<bool, Error> {
    let user = requests::caller(ctx)?.id;
    let request = one(ctx, id).await?;
    if request.requester != user {
        return Err(Error::RequestUnknown);
    }
    // By its state now: the handler may have answered it meanwhile
    let removed = sqlx::query(
        "DELETE FROM calendar.request
         WHERE id = $1 AND requester = $2 AND state IN ('requested', 'in_progress')",
    )
    .bind(id)
    .bind(user)
    .execute(ctx.db())
    .await?;
    if removed.rows_affected() == 0 {
        return Err(Error::RequestClosed);
    }
    let details = json!({ "request": id });
    if let Err(error) = ctx
        .audit("calendar.request.taken_back", None, details)
        .await
    {
        tracing::error!(?error, "a taken back request is not in the audit log");
    }
    let game = match events::by_id(ctx, request.game.id).await? {
        Some(current) => current.event,
        None => request.game,
    };
    Ok(tell_taken_back(ctx, user, &game).await)
}

/// `POST /games/requests/{id}/take-back`.
pub async fn take_back(ctx: Ctx, Path(id): Path<i64>) -> Response {
    let removed = remove(&ctx, id).await;
    requests::answered(removed.map(|mailed| json!({ "mailed": mailed })))
}
