//! The settings of the Game changes tab: who the requests for new times are
//! mailed to, and the margin of the clash rules.

use chrono::TimeDelta;
use skali_module_api::axum::extract::rejection::JsonRejection;
use skali_module_api::axum::http::StatusCode;
use skali_module_api::axum::response::{IntoResponse, Response};
use skali_module_api::axum::Json;
use skali_module_api::serde::{Deserialize, Serialize};
use skali_module_api::serde_json::{json, Value};
use skali_module_api::sqlx::{self, PgConnection, PgPool};
use skali_module_api::{Ctx, DeletionResult, ListedUser, UserId, UserStatus};

use crate::clashes::MARGIN;

/// The tile whose holders handle the requests.
const HANDLERS: &str = "games-handle";
/// The narrowest and the widest margin there is, in minutes (decided by the
/// developer in skali#89-Q1). The column's check holds it to 0 to 240, the
/// range before; a margin stored above the widest is read as the widest.
const NARROWEST: i32 = 0;
const WIDEST: i32 = 120;

/// What is set.
pub struct Settings {
    pub responsible: Option<UserId>,
    pub margin: TimeDelta,
}

pub async fn settings(db: &PgPool) -> Result<Settings, sqlx::Error> {
    let stored: Option<(Option<UserId>, i32)> =
        sqlx::query_as("SELECT responsible, margin FROM calendar.game_changes")
            .fetch_optional(db)
            .await?;
    let (responsible, margin) = stored.map_or((None, MARGIN), |(responsible, minutes)| {
        (responsible, TimeDelta::minutes(minutes.min(WIDEST).into()))
    });
    Ok(Settings {
        responsible,
        margin,
    })
}

/// Who can be responsible: the holders of the handlers' tile who have an
/// address and get mail.
pub async fn eligible(ctx: &Ctx) -> Result<Vec<ListedUser>, Response> {
    let mut holders = ctx
        .users()
        .holding(HANDLERS)
        .await
        .map_err(IntoResponse::into_response)?;
    holders.retain(|user| matches!(user.status, UserStatus::Invited | UserStatus::Active));
    Ok(holders)
}

fn failed(error: sqlx::Error) -> Response {
    tracing::error!(%error, "the settings of game changes failed in the database");
    StatusCode::INTERNAL_SERVER_ERROR.into_response()
}

/// The stored responsible user who is not among those who can be picked,
/// with why they get no requests.
async fn unavailable(
    ctx: &Ctx,
    responsible: Option<UserId>,
    eligible: &[ListedUser],
) -> Result<Option<Value>, Response> {
    let Some(id) = responsible.filter(|id| eligible.iter().all(|user| user.id != *id)) else {
        return Ok(None);
    };
    let users = ctx
        .users()
        .list(None)
        .await
        .map_err(IntoResponse::into_response)?;
    Ok(users.into_iter().find(|user| user.id == id).map(|user| {
        let why = match user.status {
            UserStatus::Disabled => "disabled",
            UserStatus::Registered => "no_address",
            UserStatus::Invited | UserStatus::Active => "no_tile",
        };
        json!({ "name": user.name, "why": why })
    }))
}

async fn shown(ctx: &Ctx) -> Result<Response, Response> {
    let settings = settings(ctx.db()).await.map_err(failed)?;
    let eligible = eligible(ctx).await?;
    let unavailable = unavailable(ctx, settings.responsible, &eligible).await?;
    let users: Vec<_> = eligible
        .into_iter()
        .map(|user| json!({ "id": user.id, "name": user.name }))
        .collect();
    let answer = json!({
        "responsible": settings.responsible,
        "margin": settings.margin.num_minutes(),
        "margin_range": { "lowest": NARROWEST, "highest": WIDEST },
        "users": users,
        "unavailable": unavailable,
    });
    Ok(Json(answer).into_response())
}

/// `GET /admin/game-changes`.
pub async fn read(ctx: Ctx) -> Response {
    shown(&ctx).await.unwrap_or_else(|refused| refused)
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Written {
    responsible: Option<UserId>,
    /// In minutes.
    margin: i32,
}

fn refused(reason: &str) -> Response {
    (StatusCode::BAD_REQUEST, Json(json!({ "reason": reason }))).into_response()
}

async fn save(ctx: &Ctx, written: Written) -> Result<(), Response> {
    if !(NARROWEST..=WIDEST).contains(&written.margin) {
        return Err(refused("margin_invalid"));
    }
    // The stored one is kept even when they can no longer get requests
    let stored = settings(ctx.db()).await.map_err(failed)?.responsible;
    let picked = written.responsible.filter(|id| Some(*id) != stored);
    if let Some(responsible) = picked {
        if !eligible(ctx)
            .await?
            .iter()
            .any(|user| user.id == responsible)
        {
            return Err(refused("responsible_invalid"));
        }
    }
    sqlx::query(
        "INSERT INTO calendar.game_changes (responsible, margin) VALUES ($1, $2)
         ON CONFLICT (id) DO UPDATE SET responsible = $1, margin = $2",
    )
    .bind(written.responsible)
    .bind(written.margin)
    .execute(ctx.db())
    .await
    .map_err(failed)?;
    let details = json!({ "responsible": written.responsible, "margin": written.margin });
    ctx.audit("calendar.game_changes.settings_updated", None, details)
        .await
        .map_err(|error| {
            tracing::error!(
                ?error,
                "the change of the game changes settings is not in the log"
            );
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        })
}

/// `PUT /admin/game-changes`.
pub async fn put(ctx: Ctx, body: Result<Json<Written>, JsonRejection>) -> Response {
    let Ok(Json(written)) = body else {
        return refused("settings_invalid");
    };
    match save(&ctx, written).await {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(refused) => refused,
    }
}

/// Leaves no responsible user where the deleted account was it (ADR 0016).
pub async fn forget(db: &mut PgConnection, user: UserId) -> DeletionResult {
    sqlx::query("UPDATE calendar.game_changes SET responsible = NULL WHERE responsible = $1")
        .bind(user)
        .execute(db)
        .await
        .map_err(|error| error.to_string())?;
    Ok(())
}
