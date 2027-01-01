//! The events added by hand. The routes and the commands call the same
//! function for each action.

use chrono::{DateTime, NaiveDateTime};
use chrono_tz::Tz;
use skali_module_api::axum::extract::rejection::JsonRejection;
use skali_module_api::axum::extract::Path;
use skali_module_api::axum::http::StatusCode;
use skali_module_api::axum::response::{IntoResponse, Response};
use skali_module_api::axum::Json;
use skali_module_api::serde::{Deserialize, Serialize};
use skali_module_api::serde_json::json;
use skali_module_api::{sqlx, Ctx};

use crate::events::{self, Listed};
use crate::source::{Event, Kind, Status};
use crate::{repo, svenskalag, zone};

/// An event as it is written. Times are local times of the club's timezone,
/// as `2027-08-16T18:00`.
#[derive(Debug, Deserialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Input {
    pub kind: Kind,
    /// May be left out of a match or a cup that has both its teams.
    #[serde(default)]
    pub title: String,
    pub starts_at: String,
    pub ends_at: String,
    /// Empty for a club event.
    #[serde(default)]
    pub team: String,
    #[serde(default)]
    pub venue: String,
    #[serde(default)]
    pub description: String,
    // Of a game, a match or a cup, only; dropped of another kind
    #[serde(default)]
    pub home: Option<String>,
    #[serde(default)]
    pub away: Option<String>,
    #[serde(default)]
    pub series: Option<String>,
    /// The start when left out.
    #[serde(default)]
    pub gathers_at: Option<String>,
}

/// An event with all that can be written of it, the description too.
#[derive(Debug, Serialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Written {
    #[serde(flatten)]
    pub event: Listed,
    pub description: String,
    /// The title as it was written, empty when the event is called by its teams.
    pub own_title: String,
}

/// Why an event was not written.
#[derive(Debug)]
pub enum Error {
    TitleEmpty,
    TimeInvalid,
    EndBeforeStart,
    /// No event has that id.
    EventUnknown,
    /// The event is a source's: it is changed where it comes from.
    Imported,
    Database,
    /// The event was written, but the audit log could not be.
    NotAudited,
}

/// How a time is written.
const TIME: &str = "%Y-%m-%dT%H:%M";

impl From<Written> for Input {
    /// What would write the event as it is.
    fn from(written: Written) -> Self {
        let Written {
            event,
            description,
            own_title,
        } = written;
        let time = |time: DateTime<Tz>| time.format(TIME).to_string();
        Input {
            kind: event.kind,
            title: own_title,
            starts_at: time(event.starts_at),
            ends_at: time(event.ends_at),
            team: event.team,
            venue: event.venue,
            description,
            home: event.home,
            away: event.away,
            series: event.series,
            gathers_at: (event.gathers_at != event.starts_at).then(|| time(event.gathers_at)),
        }
    }
}

/// A space may stand for the `T`, as is easier to type in a command.
pub(crate) fn time(written: &str, timezone: Tz) -> Result<DateTime<Tz>, Error> {
    NaiveDateTime::parse_from_str(&written.replacen(' ', "T", 1), TIME)
        .ok()
        .and_then(|time| svenskalag::local(time, timezone))
        .ok_or(Error::TimeInvalid)
}

fn event(input: Input, timezone: Tz) -> Result<Event, Error> {
    let starts_at = time(&input.starts_at, timezone)?;
    let ends_at = time(&input.ends_at, timezone)?;
    if ends_at < starts_at {
        return Err(Error::EndBeforeStart);
    }
    let game = matches!(input.kind, Kind::Match | Kind::Cup);
    // What a game has, and nothing else: empty is as not given
    let of_game = |value: Option<String>| {
        value
            .map(|value| value.trim().to_string())
            .filter(|value| game && !value.is_empty())
    };
    let title = input.title.trim().to_string();
    let home = of_game(input.home);
    let away = of_game(input.away);
    // A game can be called by its teams instead
    if title.is_empty() && (home.is_none() || away.is_none()) {
        return Err(Error::TitleEmpty);
    }
    let gathers_at = match of_game(input.gathers_at) {
        Some(written) => time(&written, timezone)?,
        None => starts_at,
    };
    Ok(Event {
        source_ref: String::new(),
        kind: input.kind,
        status: Status::Scheduled,
        team: input.team.trim().to_string(),
        title,
        home,
        away,
        series: of_game(input.series),
        game_mark: None,
        starts_at,
        ends_at,
        all_day: false,
        gathers_at,
        venue: input.venue.trim().to_string(),
        description: input.description.trim().to_string(),
    })
}

/// Gives the team of an event that was written its colour, should it be new.
async fn coloured(ctx: &Ctx) -> Result<(), Error> {
    let given = async {
        let mut transaction = ctx.db().begin().await?;
        repo::colour_new_teams(&mut transaction).await?;
        transaction.commit().await
    };
    given.await.map_err(|_: sqlx::Error| Error::Database)
}

/// The id only: a title or a description can name anyone.
async fn audit(ctx: &Ctx, action: &str, id: i64) -> Result<(), Error> {
    ctx.audit(action, Some(("event", &id.to_string())), json!({}))
        .await
        .map_err(|_| Error::NotAudited)
}

/// The event with that id, as it is written.
pub async fn get_event(ctx: &Ctx, id: i64) -> Result<Written, Error> {
    let stored = events::by_id(ctx, id)
        .await
        .map_err(|_| Error::Database)?
        .ok_or(Error::EventUnknown)?;
    Ok(Written {
        event: stored.event,
        description: stored.description,
        own_title: stored.own_title,
    })
}

pub async fn add_event(ctx: &Ctx, input: Input) -> Result<Written, Error> {
    let by = ctx.actor().user().map(|user| user.id);
    let id = repo::insert_manual_event(ctx.db(), &event(input, zone::of(ctx))?, by)
        .await
        .map_err(|_| Error::Database)?;
    coloured(ctx).await?;
    audit(ctx, "calendar.event.created", id).await?;
    get_event(ctx, id).await
}

/// Refuses an event that is not there, and one that was not added by hand.
async fn manual_only(ctx: &Ctx, id: i64) -> Result<(), Error> {
    match get_event(ctx, id).await?.event.origin.as_str() {
        "manual" => Ok(()),
        _ => Err(Error::Imported),
    }
}

/// Replaces what is stored of the event with that id.
pub async fn edit_event(ctx: &Ctx, id: i64, input: Input) -> Result<Written, Error> {
    manual_only(ctx, id).await?;
    if !repo::update_manual_event(ctx.db(), id, &event(input, zone::of(ctx))?)
        .await
        .map_err(|_| Error::Database)?
    {
        return Err(Error::EventUnknown);
    }
    coloured(ctx).await?;
    audit(ctx, "calendar.event.updated", id).await?;
    get_event(ctx, id).await
}

/// Moves an event added by hand to another start, with its length and its
/// gathering as they were.
pub async fn move_event(ctx: &Ctx, id: i64, to: DateTime<Tz>) -> Result<(), Error> {
    let written = get_event(ctx, id).await?;
    let by = to - written.event.starts_at;
    let (ends_at, gathers_at) = (written.event.ends_at + by, written.event.gathers_at + by);
    let gathers = gathers_at != to;
    let mut input = Input::from(written);
    let text = |time: DateTime<Tz>| time.format(TIME).to_string();
    input.starts_at = text(to);
    input.ends_at = text(ends_at);
    input.gathers_at = gathers.then(|| text(gathers_at));
    edit_event(ctx, id, input).await?;
    Ok(())
}

pub async fn delete_event(ctx: &Ctx, id: i64) -> Result<(), Error> {
    manual_only(ctx, id).await?;
    if !repo::delete_manual_event(ctx.db(), id)
        .await
        .map_err(|_| Error::Database)?
    {
        return Err(Error::EventUnknown);
    }
    audit(ctx, "calendar.event.deleted", id).await
}

/// `GET /events/{id}`: of an event added by hand only, for the form that
/// changes it. The details of any event read its description by a route of
/// their own.
pub async fn read(ctx: Ctx, Path(id): Path<i64>) -> Response {
    let found = match manual_only(&ctx, id).await {
        Ok(()) => get_event(&ctx, id).await,
        Err(error) => Err(error),
    };
    match found {
        Ok(event) => Json(event).into_response(),
        Err(error) => refused(error),
    }
}

/// `POST /events`.
pub async fn create(ctx: Ctx, body: Result<Json<Input>, JsonRejection>) -> Response {
    // Not axum's own refusal, which repeats the value it could not read
    let Ok(Json(input)) = body else {
        return reason(StatusCode::BAD_REQUEST, "event_invalid");
    };
    match add_event(&ctx, input).await {
        Ok(event) => (StatusCode::CREATED, Json(event)).into_response(),
        Err(error) => refused(error),
    }
}

/// `PUT /events/{id}`.
pub async fn update(
    ctx: Ctx,
    Path(id): Path<i64>,
    body: Result<Json<Input>, JsonRejection>,
) -> Response {
    let Ok(Json(input)) = body else {
        return reason(StatusCode::BAD_REQUEST, "event_invalid");
    };
    match edit_event(&ctx, id, input).await {
        Ok(event) => Json(event).into_response(),
        Err(error) => refused(error),
    }
}

/// `DELETE /events/{id}`.
pub async fn delete(ctx: Ctx, Path(id): Path<i64>) -> Response {
    match delete_event(&ctx, id).await {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(error) => refused(error),
    }
}

fn refused(error: Error) -> Response {
    match error {
        Error::TitleEmpty => reason(StatusCode::BAD_REQUEST, "title_empty"),
        Error::EndBeforeStart => reason(StatusCode::BAD_REQUEST, "end_before_start"),
        Error::TimeInvalid => reason(StatusCode::BAD_REQUEST, "time_invalid"),
        Error::EventUnknown => reason(StatusCode::NOT_FOUND, "event_unknown"),
        Error::Imported => reason(StatusCode::CONFLICT, "event_imported"),
        Error::Database | Error::NotAudited => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

fn reason(status: StatusCode, reason: &'static str) -> Response {
    (status, Json(json!({ "reason": reason }))).into_response()
}
