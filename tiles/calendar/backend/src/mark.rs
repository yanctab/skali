//! The answer to the tag "may be a game": a user says what the event is.

use skali_module_api::axum::extract::rejection::JsonRejection;
use skali_module_api::axum::extract::Path;
use skali_module_api::axum::http::StatusCode;
use skali_module_api::axum::response::{IntoResponse, Response};
use skali_module_api::axum::Json;
use skali_module_api::serde::Deserialize;
use skali_module_api::serde_json::json;
use skali_module_api::Ctx;

use crate::{events, repo};

#[derive(Debug, Deserialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Mark {
    /// Whether the event is a game.
    pub game: bool,
}

/// `PUT /events/{id}/game`: marks a tagged event as a game, a cup at home the
/// left side of its title, or as not a game.
pub async fn put(
    ctx: Ctx,
    Path(id): Path<i64>,
    body: Result<Json<Mark>, JsonRejection>,
) -> Response {
    let Ok(Json(mark)) = body else {
        return refused(StatusCode::BAD_REQUEST, "mark_invalid");
    };
    let failed = StatusCode::INTERNAL_SERVER_ERROR;
    let Ok(marked) = repo::mark_game(ctx.db(), id, mark.game).await else {
        return failed.into_response();
    };
    let Ok(event) = events::by_id(&ctx, id).await else {
        return failed.into_response();
    };
    let Some(event) = event else {
        return refused(StatusCode::NOT_FOUND, "event_unknown");
    };
    if !marked {
        return refused(StatusCode::CONFLICT, "not_tagged");
    }
    // The id only: a title can name anyone
    let target = id.to_string();
    let details = json!({ "game": mark.game });
    let audited = ctx.audit("calendar.event.marked", Some(("event", &target)), details);
    if audited.await.is_err() {
        return failed.into_response();
    }
    Json(event.event).into_response()
}

fn refused(status: StatusCode, reason: &'static str) -> Response {
    (status, Json(json!({ "reason": reason }))).into_response()
}
