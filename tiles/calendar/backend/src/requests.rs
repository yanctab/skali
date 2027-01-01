//! Requests for a new time of a game: who may ask, and the drafts that are
//! kept until they are sent. Each suggestion is checked by [`crate::check`].

use std::collections::HashMap;

use chrono::{DateTime, NaiveDate, NaiveTime, Utc};
use skali_module_api::axum::extract::rejection::JsonRejection;
use skali_module_api::axum::extract::Path;
use skali_module_api::axum::http::StatusCode;
use skali_module_api::axum::response::{IntoResponse, Response};
use skali_module_api::axum::Json;
use skali_module_api::serde::{Deserialize, Serialize};
use skali_module_api::serde_json::json;
use skali_module_api::sqlx::{self, postgres::PgRow, PgConnection, Row};
use skali_module_api::{Ctx, DeletionResult, Refused, User, UserId};
use tile_teams_api::Team;

use crate::aside::Aside;
use crate::check::{self, Calendar, Sent, Time, Verdict};
use crate::events::{self, Filter, Listed};
use crate::source::{Kind, Status};
use crate::{game_changes, handling, links, zone};

/// The most suggestions one request has.
const SUGGESTIONS: usize = 3;
/// The longest comment, in characters.
pub(crate) const COMMENT: usize = 1000;

/// One suggested time: a day, and a window on it or none.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Suggestion {
    pub date: NaiveDate,
    /// The earliest the game gathers. Without `to`, the time asked for.
    #[serde(default, with = "clock", skip_serializing_if = "Option::is_none")]
    pub from: Option<NaiveTime>,
    /// The latest the game ends.
    #[serde(default, with = "clock", skip_serializing_if = "Option::is_none")]
    pub to: Option<NaiveTime>,
}

/// A time of day as a time field has it: `18:30`.
mod clock {
    use chrono::NaiveTime;
    use skali_module_api::serde::{de, Deserialize, Deserializer, Serializer};

    const FORM: &str = "%H:%M";

    pub fn serialize<S: Serializer>(time: &Option<NaiveTime>, to: S) -> Result<S::Ok, S::Error> {
        match time {
            Some(time) => to.collect_str(&time.format(FORM)),
            None => to.serialize_none(),
        }
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(from: D) -> Result<Option<NaiveTime>, D::Error> {
        // The crate path of `Deserialize` is skali's
        <Option<String> as Deserialize>::deserialize(from)?
            .map(|text| NaiveTime::parse_from_str(&text, FORM).map_err(de::Error::custom))
            .transpose()
    }
}

/// The suggestions of one game, to be checked.
#[derive(Debug, Deserialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Checked {
    game: i64,
    suggestions: Vec<Suggestion>,
}

/// A draft as it is written.
#[derive(Debug, Deserialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Written {
    suggestions: Vec<Suggestion>,
    #[serde(default)]
    comment: String,
}

/// A request that is not sent yet.
#[derive(Debug, Serialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Draft {
    id: i64,
    /// As the calendar has it now, else as it was when the draft was made.
    game: Listed,
    suggestions: Vec<Suggestion>,
    comment: String,
}

/// What the caller may ask for, and their drafts.
#[derive(Debug, Serialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Mine {
    /// The calendar's names of the teams they coach.
    teams: Vec<String>,
    /// Set for a handler and an admin, who may ask for any team's game.
    any: bool,
    /// The earliest game first.
    drafts: Vec<Draft>,
}

/// Why nothing was asked.
#[derive(Debug)]
pub enum Error {
    Refused(Refused),
    GameUnknown,
    /// The caller has no draft with that id.
    DraftUnknown,
    /// No sent request has that id.
    RequestUnknown,
    /// The request is past what was asked of it.
    RequestClosed,
    /// The agreed time cannot be read.
    TimeInvalid,
    /// The game has a request that is requested or in progress.
    RequestOpen,
    /// Only a coming match of a team that is not cancelled can be moved.
    GameNotAskable,
    /// None, more than three, or ones that cannot be read.
    SuggestionsInvalid,
    /// A latest time without an earliest one, or not after it.
    WindowInvalid,
    DatePast,
    CommentTooLong,
    Database,
}

impl From<sqlx::Error> for Error {
    fn from(error: sqlx::Error) -> Self {
        tracing::error!(%error, "a request for a new time failed in the database");
        Error::Database
    }
}

impl IntoResponse for Error {
    fn into_response(self) -> Response {
        let (status, reason) = match self {
            Error::Refused(refused) => return refused.into_response(),
            Error::GameUnknown => (StatusCode::NOT_FOUND, "game_unknown"),
            Error::DraftUnknown => (StatusCode::NOT_FOUND, "draft_unknown"),
            Error::RequestUnknown => (StatusCode::NOT_FOUND, "request_unknown"),
            Error::RequestClosed => (StatusCode::CONFLICT, "request_closed"),
            Error::RequestOpen => (StatusCode::CONFLICT, "request_open"),
            Error::TimeInvalid => (StatusCode::BAD_REQUEST, "time_invalid"),
            Error::GameNotAskable => (StatusCode::BAD_REQUEST, "game_not_askable"),
            Error::SuggestionsInvalid => (StatusCode::BAD_REQUEST, "suggestions_invalid"),
            Error::WindowInvalid => (StatusCode::BAD_REQUEST, "window_invalid"),
            Error::DatePast => (StatusCode::BAD_REQUEST, "date_past"),
            Error::CommentTooLong => (StatusCode::BAD_REQUEST, "comment_too_long"),
            Error::Database => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
        };
        (status, Json(json!({ "reason": reason }))).into_response()
    }
}

pub(crate) fn answered(read: Result<impl Serialize, Error>) -> Response {
    match read {
        Ok(answer) => Json(answer).into_response(),
        Err(error) => error.into_response(),
    }
}

pub(crate) fn caller(ctx: &Ctx) -> Result<&User, Error> {
    ctx.actor()
        .user()
        .ok_or(Error::Refused(Refused::LoginRequired))
}

/// The calendar names of the teams the user is a coach of. Own links do not
/// count: anyone can write one.
pub(crate) fn coached(user: UserId, teams: &HashMap<String, Team>) -> Vec<String> {
    let mut names: Vec<String> = teams
        .iter()
        .filter(|(_, team)| team.coaches.iter().any(|coach| coach.user == Some(user)))
        .map(|(name, _)| name.clone())
        .collect();
    names.sort();
    names
}

/// Whether the user may ask for a new time of the game: a coach of one of its
/// teams, a handler or an admin. An internal game has two teams.
fn may_ask(
    user: &User,
    handler: bool,
    game: &Listed,
    events: &[Listed],
    teams: &HashMap<String, Team>,
) -> Result<(), Error> {
    let coached = coached(user.id, teams);
    let mut entries = std::iter::once(game).chain(check::twins(game, events));
    if user.is_admin || handler || entries.any(|entry| coached.contains(&entry.team)) {
        Ok(())
    } else {
        Err(Error::Refused(Refused::Forbidden))
    }
}

/// The matches and cups from today on that are not cancelled.
pub(crate) async fn coming(ctx: &Ctx) -> Result<Vec<Listed>, sqlx::Error> {
    let filter = Filter {
        teams: Vec::new(),
        club: false,
        kinds: Some(vec![Kind::Match, Kind::Cup]),
        origin: None,
        status: Some(Status::Scheduled),
        from: Some(zone::today(ctx)),
        to: None,
        before: None,
        limit: None,
        offset: 0,
        ids: None,
    };
    Ok(events::list(ctx, &filter).await?.events)
}

/// What a check of one game reads.
pub(crate) struct Asked {
    pub(crate) game: Listed,
    pub(crate) coming: Vec<Listed>,
    /// With the requester's own links.
    pub(crate) teams: HashMap<String, Team>,
}

/// Reads the game, and refuses the caller who may not ask for it.
pub(crate) async fn asked(ctx: &Ctx, id: i64) -> Result<Asked, Error> {
    let user = caller(ctx)?;
    let seen = links::seen(ctx, &[], true)
        .await
        .map_err(|_| Error::Database)?;
    let coming = coming(ctx).await?;
    let game = events::by_id(ctx, id)
        .await?
        .ok_or(Error::GameUnknown)?
        .event;
    let handler = handling::handles(ctx).await;
    may_ask(user, handler, &game, &coming, &seen.paired)?;
    let askable = game.kind == Kind::Match
        && game.status == Status::Scheduled
        && !game.team.is_empty()
        && game.ends_at > Utc::now();
    if !askable {
        return Err(Error::GameNotAskable);
    }
    Ok(Asked {
        game,
        coming,
        teams: seen.teams,
    })
}

pub(crate) fn valid(suggestions: &[Suggestion], today: NaiveDate) -> Result<(), Error> {
    if !(1..=SUGGESTIONS).contains(&suggestions.len()) {
        return Err(Error::SuggestionsInvalid);
    }
    for &Suggestion { date, from, to } in suggestions {
        if to.is_some() && from.is_none_or(|from| to <= Some(from)) {
            return Err(Error::WindowInvalid);
        }
        if date < today {
            return Err(Error::DatePast);
        }
    }
    Ok(())
}

/// The verdict of each suggestion, in their order.
async fn verdicts(ctx: &Ctx, checked: Checked) -> Result<Vec<Verdict>, Error> {
    let asked = asked(ctx, checked.game).await?;
    valid(&checked.suggestions, zone::today(ctx))?;
    let sent = sent(ctx).await?;
    let calendar = Calendar {
        coming: &asked.coming,
        sent: &sent,
        teams: &asked.teams,
        timezone: zone::of(ctx),
        margin: game_changes::settings(ctx.db()).await?.margin,
        aside: &Aside::load(ctx.db()).await?,
    };
    Ok(checked
        .suggestions
        .iter()
        .map(|suggestion| check::check(suggestion, &asked.game, &calendar))
        .collect())
}

/// `POST /games/requests/check`.
pub async fn check_suggestions(ctx: Ctx, body: Result<Json<Checked>, JsonRejection>) -> Response {
    let checked = match body {
        Ok(Json(checked)) => verdicts(&ctx, checked).await,
        Err(_) => Err(Error::SuggestionsInvalid),
    };
    answered(checked.map(|verdicts| json!({ "verdicts": verdicts })))
}

/// Whether the game has a request that is requested or in progress, of either
/// entry of an internal one.
pub(crate) async fn open(ctx: &Ctx, game: &Listed, coming: &[Listed]) -> Result<bool, sqlx::Error> {
    let entries: Vec<i64> = std::iter::once(game)
        .chain(check::twins(game, coming))
        .map(|entry| entry.id)
        .collect();
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT FROM calendar.request
         WHERE event_id = ANY($1) AND state IN ('requested', 'in_progress')
           AND closed_at IS NULL)",
    )
    .bind(entries)
    .fetch_one(ctx.db())
    .await
}

/// Keeps the caller's draft of the game, in place of the one there was.
async fn add_draft(ctx: &Ctx, id: i64, written: Written) -> Result<(), Error> {
    let user = caller(ctx)?.id;
    let asked = asked(ctx, id).await?;
    if open(ctx, &asked.game, &asked.coming).await? {
        return Err(Error::RequestOpen);
    }
    valid(&written.suggestions, zone::today(ctx))?;
    let comment = written.comment.trim();
    if comment.chars().count() > COMMENT {
        return Err(Error::CommentTooLong);
    }
    let mut tx = ctx.db().begin().await?;
    let request: i64 = sqlx::query_scalar(
        "INSERT INTO calendar.request (state, requester, event_id, uid, origin, team, title,
             home, away, series, starts_at, ends_at, gathers_at, all_day, venue, comment)
         SELECT 'draft', $1, id, source_ref, origin, team, title, home, away, series,
             starts_at, ends_at, gathers_at, all_day, venue, $3
         FROM calendar.event WHERE id = $2
         ON CONFLICT (requester, event_id) WHERE state = 'draft'
         DO UPDATE SET comment = excluded.comment
         RETURNING id",
    )
    .bind(user)
    .bind(id)
    .bind(comment)
    .fetch_one(&mut *tx)
    .await?;
    sqlx::query("DELETE FROM calendar.request_suggestion WHERE request_id = $1")
        .bind(request)
        .execute(&mut *tx)
        .await?;
    for (position, suggestion) in (0_i16..).zip(&written.suggestions) {
        sqlx::query(
            "INSERT INTO calendar.request_suggestion (request_id, position, day, earliest, latest)
             VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(request)
        .bind(position)
        .bind(suggestion.date)
        .bind(suggestion.from)
        .bind(suggestion.to)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(())
}

/// `PUT /games/requests/drafts/{id}`, the id of the game.
pub async fn put_draft(
    ctx: Ctx,
    Path(id): Path<i64>,
    body: Result<Json<Written>, JsonRejection>,
) -> Response {
    let written = match body {
        Ok(Json(written)) => add_draft(&ctx, id, written).await,
        Err(_) => Err(Error::SuggestionsInvalid),
    };
    match written {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(error) => error.into_response(),
    }
}

/// Removes the caller's own draft. A sent request is not one.
async fn remove_draft(ctx: &Ctx, id: i64) -> Result<(), Error> {
    let user = caller(ctx)?.id;
    let removed = sqlx::query(
        "DELETE FROM calendar.request WHERE id = $1 AND requester = $2 AND state = 'draft'",
    )
    .bind(id)
    .bind(user)
    .execute(ctx.db())
    .await?;
    match removed.rows_affected() {
        0 => Err(Error::DraftUnknown),
        _ => Ok(()),
    }
}

/// `DELETE /games/requests/{id}`, the id of the draft.
pub async fn delete_draft(ctx: Ctx, Path(id): Path<i64>) -> Response {
    match remove_draft(&ctx, id).await {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(error) => error.into_response(),
    }
}

/// A request as it is stored, with its copy of the game.
pub(crate) struct Stored {
    pub(crate) id: i64,
    pub(crate) requester: UserId,
    pub(crate) state: String,
    pub(crate) game: Listed,
    pub(crate) agreed_at: Option<DateTime<Utc>>,
    pub(crate) comment: String,
    pub(crate) suggestions: Vec<Suggestion>,
    /// The handler's comment, empty when there is none.
    pub(crate) answer: String,
    /// The time the handler suggests instead.
    pub(crate) offer: Option<Suggestion>,
    /// The handler's last answer has gone to the coaches.
    pub(crate) coaches_sent: bool,
    /// A sync has moved or removed its game, and the handler has not said
    /// that they have seen it.
    pub(crate) to_review: bool,
    /// Send to coaches has told them of that.
    pub(crate) review_sent: bool,
}

fn stored(ctx: &Ctx, row: PgRow) -> Result<Stored, sqlx::Error> {
    let timezone = zone::of(ctx);
    let time = |column: &str| {
        row.try_get::<DateTime<Utc>, _>(column)
            .map(|time| time.with_timezone(&timezone))
    };
    Ok(Stored {
        id: row.try_get("id")?,
        requester: row.try_get("requester")?,
        state: row.try_get("state")?,
        game: Listed {
            id: row.try_get("event_id")?,
            origin: row.try_get("origin")?,
            kind: Kind::Match,
            status: Status::Scheduled,
            team: row.try_get("team")?,
            home: row.try_get("home")?,
            away: row.try_get("away")?,
            series: row.try_get("series")?,
            maybe_game: false,
            marked: false,
            title: row.try_get("title")?,
            starts_at: time("starts_at")?,
            ends_at: time("ends_at")?,
            all_day: row.try_get("all_day")?,
            gathers_at: time("gathers_at")?,
            venue: row.try_get("venue")?,
        },
        agreed_at: row.try_get("agreed_at")?,
        comment: row.try_get("comment")?,
        suggestions: Vec::new(),
        answer: row.try_get("answer")?,
        coaches_sent: row.try_get("coaches_sent")?,
        to_review: row.try_get("to_review")?,
        review_sent: row.try_get("review_sent")?,
        offer: match row.try_get("offer_day")? {
            Some(date) => Some(Suggestion {
                date,
                from: row.try_get("offer_earliest")?,
                to: row.try_get("offer_latest")?,
            }),
            None => None,
        },
    })
}

/// The requests in one of these states, of one requester or of all, the
/// earliest game first.
pub(crate) async fn requests(
    ctx: &Ctx,
    states: &[&str],
    requester: Option<UserId>,
) -> Result<Vec<Stored>, sqlx::Error> {
    let rows = sqlx::query(
        "SELECT * FROM calendar.request
         WHERE state = ANY($1) AND ($2::bigint IS NULL OR requester = $2)
           AND closed_at IS NULL
         ORDER BY starts_at, id",
    )
    .bind(states)
    .bind(requester)
    .fetch_all(ctx.db())
    .await?;
    let mut requests = rows
        .into_iter()
        .map(|row| stored(ctx, row))
        .collect::<Result<Vec<_>, _>>()?;
    let ids: Vec<i64> = requests.iter().map(|request| request.id).collect();
    let rows = sqlx::query(
        "SELECT * FROM calendar.request_suggestion
         WHERE request_id = ANY($1) ORDER BY request_id, position",
    )
    .bind(ids)
    .fetch_all(ctx.db())
    .await?;
    for row in rows {
        let id: i64 = row.try_get("request_id")?;
        if let Some(request) = requests.iter_mut().find(|request| request.id == id) {
            request.suggestions.push(Suggestion {
                date: row.try_get("day")?,
                from: row.try_get("earliest")?,
                to: row.try_get("latest")?,
            });
        }
    }
    Ok(requests)
}

/// The requests that are sent, which count in others' checks. After the
/// handler's new suggestion only that one counts, since the requester's times
/// were declined. Of the accepted requests of a game the last asked holds. One
/// whose game a sync removed counts for nothing, also while it is open.
pub(crate) async fn sent(ctx: &Ctx) -> Result<Vec<Sent>, sqlx::Error> {
    let timezone = zone::of(ctx);
    let mut requests = requests(ctx, &["requested", "in_progress", "accepted"], None).await?;
    let games: Vec<i64> = requests.iter().map(|one| one.game.id).collect();
    let existing: Vec<i64> = sqlx::query_scalar("SELECT id FROM calendar.event WHERE id = ANY($1)")
        .bind(&games)
        .fetch_all(ctx.db())
        .await?;
    requests.retain(|one| existing.contains(&one.game.id));
    let mut held = HashMap::new();
    for request in requests.iter().filter(|one| one.agreed_at.is_some()) {
        let last = held.entry(request.game.id).or_insert(request.id);
        *last = request.id.max(*last);
    }
    Ok(requests
        .into_iter()
        .filter(|one| one.agreed_at.is_none() || held.get(&one.game.id) == Some(&one.id))
        .map(|request| Sent {
            time: match (request.agreed_at, request.offer) {
                (Some(at), _) => Time::Agreed(at.with_timezone(&timezone)),
                (None, Some(offer)) => Time::Asked(vec![offer]),
                (None, None) => Time::Asked(request.suggestions),
            },
            game: request.game,
        })
        .collect())
}

async fn mine(ctx: &Ctx) -> Result<Mine, Error> {
    let user = caller(ctx)?;
    let seen = links::seen(ctx, &[], true)
        .await
        .map_err(|_| Error::Database)?;
    let mut drafts = Vec::new();
    for request in requests(ctx, &["draft"], Some(user.id)).await? {
        let current = events::by_id(ctx, request.game.id).await?;
        drafts.push(Draft {
            id: request.id,
            game: current.map_or(request.game, |stored| stored.event),
            suggestions: request.suggestions,
            comment: request.comment,
        });
    }
    Ok(Mine {
        teams: coached(user.id, &seen.paired),
        any: user.is_admin || handling::handles(ctx).await,
        drafts,
    })
}

/// `GET /games/requests`.
pub async fn read_mine(ctx: Ctx) -> Response {
    answered(mine(&ctx).await)
}

/// Removes the requests of a user whose account is being deleted
/// (ADR 0016).
pub async fn forget(db: &mut PgConnection, user: UserId) -> DeletionResult {
    sqlx::query("DELETE FROM calendar.request_told WHERE user_id = $1")
        .bind(user)
        .execute(&mut *db)
        .await
        .map_err(|error| error.to_string())?;
    sqlx::query("DELETE FROM calendar.request WHERE requester = $1")
        .bind(user)
        .execute(db)
        .await
        .map_err(|error| error.to_string())?;
    Ok(())
}
