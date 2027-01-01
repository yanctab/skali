//! To review: the requests whose game a sync moved or removed, and what the
//! handler then does with them.

use chrono::{DateTime, Utc};
use skali_module_api::axum::extract::rejection::JsonRejection;
use skali_module_api::axum::extract::Path;
use skali_module_api::axum::http::StatusCode;
use skali_module_api::axum::response::{IntoResponse, Response};
use skali_module_api::axum::Json;
use skali_module_api::serde::Deserialize;
use skali_module_api::serde_json::json;
use skali_module_api::sqlx::{self, PgConnection};
use skali_module_api::Ctx;

use crate::requests::Error;
use crate::zone;

/// Marks the open requests of the event To review, if `starts_at` is not when
/// it starts now. Called before the event is updated.
pub async fn mark_moved(
    db: &mut PgConnection,
    event: i64,
    starts_at: DateTime<Utc>,
) -> Result<(), sqlx::Error> {
    let marked = sqlx::query_scalar(
        "UPDATE calendar.request AS request SET to_review = true, review_sent = false
         FROM calendar.event AS event
         WHERE request.event_id = event.id AND event.id = $1 AND event.starts_at <> $2
           AND request.state <> 'draft' AND request.closed_at IS NULL
         RETURNING request.id",
    )
    .bind(event)
    .bind(starts_at)
    .fetch_all(&mut *db)
    .await?;
    forget_told(db, marked).await
}

/// Marks the open requests of these events, which are to be deleted, To review.
pub async fn mark_gone(db: &mut PgConnection, events: &[i64]) -> Result<(), sqlx::Error> {
    let marked = sqlx::query_scalar(
        "UPDATE calendar.request SET to_review = true, review_sent = false
         WHERE event_id = ANY($1) AND state <> 'draft' AND closed_at IS NULL
         RETURNING id",
    )
    .bind(events)
    .fetch_all(&mut *db)
    .await?;
    forget_told(db, marked).await
}

/// What they got of these requests says nothing of the change: all are told.
async fn forget_told(db: &mut PgConnection, requests: Vec<i64>) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM calendar.request_told WHERE request_id = ANY($1)")
        .bind(requests)
        .execute(db)
        .await?;
    Ok(())
}

/// Closes each request whose game has been played, the day after in the club's
/// timezone, and deletes those closed more than 12 months before `now`. A game
/// the calendar no longer has is gone by its copy, and an accepted one by its
/// agreed time where that is later.
pub async fn end(ctx: &Ctx, now: DateTime<Utc>) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE calendar.request AS request SET closed_at = $1
         WHERE state <> 'draft' AND closed_at IS NULL
           AND (greatest(
                   coalesce(
                       (SELECT ends_at FROM calendar.event WHERE id = request.event_id),
                       ends_at
                   ) - interval '1 microsecond',
                   agreed_at
               ) AT TIME ZONE $2)::date < ($1 AT TIME ZONE $2)::date",
    )
    .bind(now)
    .bind(zone::of(ctx).name())
    .execute(ctx.db())
    .await?;
    sqlx::query("DELETE FROM calendar.request WHERE closed_at < $1 - interval '12 months'")
        .bind(now)
        .execute(ctx.db())
        .await?;
    Ok(())
}

/// The requests to close.
#[derive(Debug, Deserialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Closed {
    requests: Vec<i64>,
}

/// Ends the sent requests with these ids.
async fn close_requests(ctx: &Ctx, ids: &[i64]) -> Result<(), Error> {
    let closed = sqlx::query(
        "UPDATE calendar.request SET closed_at = now()
         WHERE id = ANY($1) AND state <> 'draft' AND closed_at IS NULL",
    )
    .bind(ids)
    .execute(ctx.db())
    .await?;
    if closed.rows_affected() == 0 {
        return Err(Error::RequestUnknown);
    }
    let details = json!({ "requests": ids });
    if let Err(error) = ctx.audit("calendar.request.closed", None, details).await {
        tracing::error!(?error, "a closed request is not in the audit log");
    }
    Ok(())
}

/// Takes the review mark off a request, which stays as it is.
async fn keep(ctx: &Ctx, id: i64) -> Result<(), Error> {
    let kept = sqlx::query(
        "UPDATE calendar.request SET to_review = false
         WHERE id = $1 AND to_review AND closed_at IS NULL",
    )
    .bind(id)
    .execute(ctx.db())
    .await?;
    if kept.rows_affected() == 0 {
        return Err(Error::RequestUnknown);
    }
    let details = json!({ "request": id });
    if let Err(error) = ctx.audit("calendar.request.kept_open", None, details).await {
        tracing::error!(?error, "a request kept open is not in the audit log");
    }
    Ok(())
}

fn done(result: Result<(), Error>) -> Response {
    match result {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(error) => error.into_response(),
    }
}

/// `POST /games/requests/close`.
pub async fn close(ctx: Ctx, body: Result<Json<Closed>, JsonRejection>) -> Response {
    match body {
        Ok(Json(closed)) => done(close_requests(&ctx, &closed.requests).await),
        Err(_) => done(Err(Error::RequestUnknown)),
    }
}

/// `POST /games/requests/{id}/keep-open`.
pub async fn keep_open(ctx: Ctx, Path(id): Path<i64>) -> Response {
    done(keep(&ctx, id).await)
}
