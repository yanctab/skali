//! Send to coaches: the handler tells the coaches and the requester of each
//! ticked request what is answered.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use chrono_tz::Tz;
use skali_module_api::axum::extract::rejection::JsonRejection;
use skali_module_api::axum::http::StatusCode;
use skali_module_api::axum::response::{IntoResponse, Response};
use skali_module_api::axum::Json;
use skali_module_api::serde::{Deserialize, Serialize};
use skali_module_api::serde_json::json;
use skali_module_api::{sqlx, Ctx, MailError, MailToUser, UserId};

use crate::events::{self, Listed};
use crate::handling::Review;
use crate::requests::{self, Stored};
use crate::{check, handling, pairs, request_mail, zone};

/// The ticked requests.
#[derive(Debug, Deserialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Ticked {
    requests: Vec<i64>,
}

/// A ticked request, with its game as the calendar has it and who is told of
/// it.
struct Told {
    request: Stored,
    game: Listed,
    /// What a sync did to the game, if it is to review.
    review: Option<Review>,
    users: Vec<UserId>,
}

/// Who is told of the ticked requests, and the coaches who cannot be.
#[derive(Default)]
struct Recipients {
    told: Vec<Told>,
    /// The coaches' names of their users.
    names: HashMap<UserId, String>,
    /// The coaches who are no user, by name.
    unlinked: BTreeSet<String>,
}

/// Why someone got no mail.
#[derive(Debug, Clone, Copy, Serialize)]
#[serde(crate = "skali_module_api::serde", rename_all = "snake_case")]
enum Why {
    NoUser,
    NoAddress,
    /// The mail to them was not sent.
    Failed,
}

#[derive(Debug, Serialize)]
#[serde(crate = "skali_module_api::serde")]
struct WithoutMail {
    name: String,
    why: Why,
}

/// What came of the sending.
#[derive(Debug, Serialize)]
#[serde(crate = "skali_module_api::serde")]
struct Done {
    /// How many got their mail.
    mailed: usize,
    /// By name.
    without_mail: Vec<WithoutMail>,
}

/// The requester and the coaches of the game's teams, of both entries of an
/// internal one, who have not got the answer. Own links do not count.
async fn recipients(ctx: &Ctx, chosen: Vec<Stored>) -> Result<Recipients, sqlx::Error> {
    let coming = requests::coming(ctx).await?;
    let teams = pairs::paired_teams(ctx).await?;
    let mut recipients = Recipients::default();
    for request in chosen {
        let current = events::by_id(ctx, request.game.id).await?;
        let review = Review::of(request.to_review, current.is_none());
        let game = current.map_or_else(|| request.game.clone(), |stored| stored.event);
        let mut users = vec![request.requester];
        let coaches = std::iter::once(&game)
            .chain(check::twins(&game, &coming))
            .filter_map(|entry| teams.get(&entry.team))
            .flat_map(|team| &team.coaches);
        for coach in coaches {
            let Some(user) = coach.user else {
                recipients.unlinked.insert(coach.name.clone());
                continue;
            };
            recipients.names.insert(user, coach.name.clone());
            if !users.contains(&user) {
                users.push(user);
            }
        }
        let got: Vec<UserId> =
            sqlx::query_scalar("SELECT user_id FROM calendar.request_told WHERE request_id = $1")
                .bind(request.id)
                .fetch_all(ctx.db())
                .await?;
        users.retain(|user| !got.contains(user));
        recipients.told.push(Told {
            request,
            game,
            review,
            users,
        });
    }
    Ok(recipients)
}

/// One mail per person, with all their games.
fn mails(ctx: &Ctx, told: &[Told]) -> Vec<MailToUser> {
    let timezone: Tz = zone::of(ctx);
    let answered: Vec<request_mail::Answered> = told
        .iter()
        .map(|one| request_mail::Answered {
            game: &one.game,
            review: one.review,
            state: &one.request.state,
            agreed_at: one.request.agreed_at.map(|at| at.with_timezone(&timezone)),
            offer: one.request.offer,
            comment: &one.request.answer,
        })
        .collect();
    let mut games: BTreeMap<UserId, Vec<&request_mail::Answered>> = BTreeMap::new();
    for (one, answered) in told.iter().zip(&answered) {
        for user in &one.users {
            games.entry(*user).or_default().push(answered);
        }
    }
    games
        .into_iter()
        .map(|(to, games)| {
            let (subject, text) = request_mail::answers(ctx, &games);
            MailToUser {
                to,
                subject,
                text,
                attachments: Vec::new(),
            }
        })
        .collect()
}

/// Mails each person, replying to the handler, in calls of at most 50.
async fn deliver(
    ctx: &Ctx,
    mails: Vec<MailToUser>,
) -> Result<Vec<(UserId, Result<(), MailError>)>, MailError> {
    let mut mails = mails.into_iter().peekable();
    let mut results = Vec::new();
    while mails.peek().is_some() {
        let some: Vec<MailToUser> = mails.by_ref().take(50).collect();
        results.extend(ctx.mail().reply_to_actor().send_to_users(some).await?);
    }
    Ok(results)
}

/// Keeps who got the answer to each request. A request whose every mail went
/// out is sent; one without an address gets none.
async fn mark(
    tx: &mut sqlx::PgConnection,
    told: &[Told],
    results: &[(UserId, Result<(), MailError>)],
) -> Result<(), sqlx::Error> {
    let result = |user: &UserId| results.iter().find(|(to, _)| to == user).map(|one| &one.1);
    for one in told {
        let got: Vec<UserId> = one
            .users
            .iter()
            .copied()
            .filter(|user| matches!(result(user), Some(Ok(()))))
            .collect();
        sqlx::query(
            "INSERT INTO calendar.request_told (request_id, user_id)
             SELECT $1, unnest($2::bigint[])",
        )
        .bind(one.request.id)
        .bind(got)
        .execute(&mut *tx)
        .await?;
        let all_out = one
            .users
            .iter()
            .all(|user| matches!(result(user), Some(Ok(()) | Err(MailError::NoAddress))));
        sqlx::query(
            "UPDATE calendar.request SET coaches_sent = $2, review_sent = $2 WHERE id = $1",
        )
        .bind(one.request.id)
        .bind(all_out)
        .execute(&mut *tx)
        .await?;
    }
    Ok(())
}

/// How many got their mail, and who got none and why, by name.
async fn done(
    ctx: &Ctx,
    mut recipients: Recipients,
    results: &[(UserId, Result<(), MailError>)],
) -> Result<Done, sqlx::Error> {
    let ids: Vec<UserId> = results.iter().map(|(user, _)| *user).collect();
    // A requester who coaches none of the games is named as their user is
    for (user, name) in ctx.display_names(&ids).await? {
        recipients.names.entry(user).or_insert(name.to_string());
    }
    let mut without_mail: Vec<WithoutMail> = recipients
        .unlinked
        .into_iter()
        .map(|name| WithoutMail {
            name,
            why: Why::NoUser,
        })
        .collect();
    for (user, result) in results {
        let why = match result {
            Ok(()) => continue,
            Err(MailError::NoAddress) => Why::NoAddress,
            Err(_) => Why::Failed,
        };
        let name = recipients.names.get(user).cloned().unwrap_or_default();
        without_mail.push(WithoutMail { name, why });
    }
    without_mail.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(Done {
        mailed: results.iter().filter(|(_, result)| result.is_ok()).count(),
        without_mail,
    })
}

/// Why nothing was sent.
enum Unsent {
    /// A ticked request is not answered since it was last sent.
    Unchanged,
    MailFailed(MailError),
    Database(sqlx::Error),
}

impl From<sqlx::Error> for Unsent {
    fn from(error: sqlx::Error) -> Self {
        Unsent::Database(error)
    }
}

impl IntoResponse for Unsent {
    fn into_response(self) -> Response {
        let (status, reason) = match self {
            Unsent::Unchanged => (StatusCode::CONFLICT, "request_unchanged"),
            Unsent::MailFailed(error) => {
                tracing::warn!(%error, "the answers were not mailed to the coaches");
                (StatusCode::BAD_GATEWAY, "mail_failed")
            }
            Unsent::Database(error) => {
                tracing::error!(%error, "send to coaches failed in the database");
                return StatusCode::INTERNAL_SERVER_ERROR.into_response();
            }
        };
        (status, Json(json!({ "reason": reason }))).into_response()
    }
}

async fn send_to_coaches(ctx: &Ctx, ids: &[i64]) -> Result<Done, Unsent> {
    let mut tx = ctx.db().begin().await?;
    // Held until the mails have gone: they are sent once, and of the answer as
    // it is
    sqlx::query("SELECT FROM calendar.request WHERE id = ANY($1) ORDER BY id FOR UPDATE")
        .bind(ids)
        .execute(&mut *tx)
        .await?;
    let mut chosen: Vec<Stored> = Vec::new();
    for one in requests::requests(ctx, &handling::SENT, None).await? {
        if !ids.contains(&one.id) {
            continue;
        }
        let current = events::by_id(ctx, one.game.id).await?;
        let game = current.as_ref().map_or(&one.game, |stored| &stored.event);
        if handling::is_to_send(&one, game) {
            chosen.push(one);
        }
    }
    if chosen.len() != ids.len() {
        return Err(Unsent::Unchanged);
    }
    let recipients = recipients(ctx, chosen).await?;
    let results = deliver(ctx, mails(ctx, &recipients.told))
        .await
        .map_err(Unsent::MailFailed)?;
    mark(&mut tx, &recipients.told, &results).await?;
    tx.commit().await?;
    let done = done(ctx, recipients, &results).await?;
    let users: Vec<UserId> = results
        .iter()
        .filter(|(_, result)| result.is_ok())
        .map(|(user, _)| *user)
        .collect();
    let details = json!({
        "requests": ids,
        "recipients": done.mailed,
        "users": users,
        "without_mail": done.without_mail.len(),
    });
    // The mails have gone: saying that they were not would have them sent again
    if let Err(error) = ctx
        .audit("calendar.request.sent_to_coaches", None, details)
        .await
    {
        tracing::error!(?error, "a send to coaches is not in the audit log");
    }
    Ok(done)
}

/// `POST /games/requests/send-to-coaches`.
pub async fn send(ctx: Ctx, body: Result<Json<Ticked>, JsonRejection>) -> Response {
    let Ok(Json(ticked)) = body else {
        let reason = json!({ "reason": "nothing_to_send" });
        return (StatusCode::BAD_REQUEST, Json(reason)).into_response();
    };
    match send_to_coaches(&ctx, &ticked.requests).await {
        Ok(done) => Json(done).into_response(),
        Err(unsent) => unsent.into_response(),
    }
}
