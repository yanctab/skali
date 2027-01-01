//! The filter and view a logged-in user left a reading tile's calendar with,
//! one to each user and tile. A visitor's is kept by the browser.

use skali_module_api::axum::extract::rejection::JsonRejection;
use skali_module_api::axum::http::StatusCode;
use skali_module_api::axum::response::{IntoResponse, Response};
use skali_module_api::axum::Json;
use skali_module_api::serde::{Deserialize, Serialize};
use skali_module_api::serde_json::json;
use skali_module_api::sqlx::PgConnection;
use skali_module_api::{Ctx, DeletionResult, Refused, UserId};

use crate::links::Link;
use crate::repo;
use crate::source::Kind;

/// The filter as a page saves it. The date is not part of it.
#[derive(Debug, Serialize, Deserialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct SavedFilter {
    teams: Vec<String>,
    /// The coaches picked on the game schedule, by name. This and the boxes
    /// are left out where nothing is picked or ticked.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    coaches: Vec<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    clashes: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    other_halls: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    requests: bool,
    /// A season, such as `HT-26`; empty for all.
    season: String,
    kinds: Vec<Kind>,
    origins: Vec<Origin>,
    club_events: bool,
    view: View,
    /// The caller's own links, on the game schedule.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub links: Vec<Link>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(crate = "skali_module_api::serde", rename_all = "lowercase")]
enum Origin {
    Svenskalag,
    Manual,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(crate = "skali_module_api::serde", rename_all = "lowercase")]
enum View {
    List,
    Day,
    Week,
    Month,
}

/// The id of the caller: only a logged-in one has a filter here.
fn user_id(ctx: &Ctx) -> Result<UserId, Refused> {
    ctx.actor()
        .user()
        .map(|user| user.id)
        .ok_or(Refused::LoginRequired)
}

/// `GET .../filter` of the tile.
pub async fn read(ctx: Ctx, tile_id: &str) -> Response {
    let user = match user_id(&ctx) {
        Ok(user) => user,
        Err(refused) => return refused.into_response(),
    };
    match repo::saved_filter(ctx.db(), user, tile_id).await {
        Ok(filter) => Json(json!({ "filter": filter })).into_response(),
        Err(_) => failed(),
    }
}

/// `PUT .../filter` of the tile: the filter takes the place of the saved one,
/// and `null` clears it.
pub async fn save(
    ctx: Ctx,
    tile_id: &str,
    body: Result<Json<Option<SavedFilter>>, JsonRejection>,
) -> Response {
    let user = match user_id(&ctx) {
        Ok(user) => user,
        Err(refused) => return refused.into_response(),
    };
    let Ok(Json(filter)) = body else {
        let reason = json!({ "reason": "filter_invalid" });
        return (StatusCode::BAD_REQUEST, Json(reason)).into_response();
    };
    let done = match filter {
        Some(filter) => repo::save_filter(ctx.db(), user, tile_id, &filter).await,
        None => repo::delete_filter(ctx.db(), user, tile_id).await,
    };
    match done {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(_) => failed(),
    }
}

/// Removes the saved filters of a user whose account is being deleted
/// (ADR 0037 §5).
pub async fn forget(db: &mut PgConnection, user: UserId) -> DeletionResult {
    repo::delete_filters(db, user)
        .await
        .map_err(|error| error.to_string())
}

fn failed() -> Response {
    StatusCode::INTERNAL_SERVER_ERROR.into_response()
}
