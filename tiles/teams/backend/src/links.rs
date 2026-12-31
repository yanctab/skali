//! The link of a coach to a user (ADR 0037): its routes and queries.

use std::collections::HashMap;

use skali_module_api::axum::extract::rejection::{JsonRejection, QueryRejection};
use skali_module_api::axum::extract::{Path, Query};
use skali_module_api::axum::http::StatusCode;
use skali_module_api::axum::response::{IntoResponse, Response};
use skali_module_api::axum::Json;
use skali_module_api::serde::{Deserialize, Serialize};
use skali_module_api::serde_json::json;
use skali_module_api::sqlx::{self, PgConnection, PgPool};
use skali_module_api::{Ctx, DeletionResult, ListedUser, UserId, UserStatus, UsersError};

use crate::api::refused;

/// Every account that is not deleted, by id.
pub async fn users(ctx: &Ctx) -> Result<HashMap<UserId, ListedUser>, UsersError> {
    let users = ctx.users().list(None).await?;
    Ok(users.into_iter().map(|user| (user.id, user)).collect())
}

#[derive(Deserialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Like {
    like: Option<String>,
}

/// What a name is known by: its words, whatever the capitals and the spaces.
pub fn name_key(name: &str) -> String {
    name.to_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Whether two names are one name.
pub fn same_name(one: &str, other: &str) -> bool {
    name_key(one) == name_key(other)
}

/// Why a sync links no user to a coach.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(crate = "skali_module_api::serde", rename_all = "snake_case")]
pub enum Why {
    NoUser,
    SeveralUsers,
}

/// The active users by name, those a sync may link a coach to: none that is
/// disabled.
pub struct Names(HashMap<String, Vec<UserId>>);

impl Names {
    pub fn of(users: &[ListedUser]) -> Names {
        let mut names: HashMap<String, Vec<UserId>> = HashMap::new();
        for user in users {
            if user.status != UserStatus::Disabled {
                names.entry(name_key(&user.name)).or_default().push(user.id);
            }
        }
        Names(names)
    }

    /// The one user with this name.
    pub fn only(&self, name: &str) -> Result<UserId, Why> {
        match self.0.get(&name_key(name)).map(Vec::as_slice) {
            Some(&[user]) => Ok(user),
            Some([_, _, ..]) => Err(Why::SeveralUsers),
            _ => Err(Why::NoUser),
        }
    }
}

/// `GET /admin/users`: the users a coach can be linked to, those whose name
/// matches `like` first, each with whether it has that very name, and whether
/// the one asking may register one.
pub async fn list(ctx: Ctx, query: Result<Query<Like>, QueryRejection>) -> Response {
    let like = query.ok().and_then(|Query(query)| query.like);
    // For the page alone: skali checks it when a user is registered
    let can_register = ctx.actor().user().is_some_and(|user| user.is_admin);
    match ctx.users().list(like.as_deref()).await {
        Ok(users) => {
            let users: Vec<_> = users
                .into_iter()
                .map(|user| {
                    let same = like
                        .as_deref()
                        .is_some_and(|like| same_name(&user.name, like));
                    json!({ "id": user.id, "name": user.name, "status": user.status,
                            "added": user.added, "same_name": same })
                })
                .collect();
            Json(json!({ "users": users, "can_register": can_register })).into_response()
        }
        Err(error) => error.into_response(),
    }
}

/// The user a coach is linked to, as it is sent.
#[derive(Deserialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct LinkBody {
    user: UserId,
}

/// `PUT /admin/teams/{id}/coaches/{coach}/user`.
pub async fn link(
    ctx: Ctx,
    Path((team, coach)): Path<(i64, i64)>,
    body: Result<Json<LinkBody>, JsonRejection>,
) -> Response {
    let Ok(Json(LinkBody { user })) = body else {
        return refused(StatusCode::BAD_REQUEST, "link_invalid");
    };
    match users(&ctx).await {
        Ok(users) if users.contains_key(&user) => {}
        Ok(_) => return refused(StatusCode::BAD_REQUEST, "user_unknown"),
        Err(error) => return error.into_response(),
    }
    match set(ctx.db(), team, coach, Some(user)).await {
        Ok(true) => audited(&ctx, "teams.coach.linked", team, coach).await,
        Ok(false) => refused(StatusCode::NOT_FOUND, "coach_unknown"),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

/// How a user is registered for a coach.
#[derive(Default, Deserialize)]
#[serde(crate = "skali_module_api::serde", default)]
pub struct RegisterBody {
    /// The coach is another person than the users who have their name.
    new_person: bool,
}

/// `POST /admin/teams/{id}/coaches/{coach}/user`: registers a user with the
/// coach's name and links it. Only an admin may, which skali checks. While a
/// user has the name, only as a `new_person`.
pub async fn register(
    ctx: Ctx,
    Path((team, coach)): Path<(i64, i64)>,
    body: Result<Json<RegisterBody>, JsonRejection>,
) -> Response {
    // A body that says nothing is not a yes
    let new_person = body.map(|Json(body)| body).unwrap_or_default().new_person;
    let found: Result<Option<(String, Option<UserId>)>, _> =
        // Only one with a user can be without a name, and that one is refused
        sqlx::query_as(
            "SELECT coalesce(name, ''), user_id FROM teams.coach WHERE id = $1 AND team_id = $2",
        )
            .bind(coach)
            .bind(team)
            .fetch_optional(ctx.db())
            .await;
    let name = match found {
        Ok(Some((name, None))) => name,
        // A second press must not leave a user that nothing is linked to
        Ok(Some((_, Some(_)))) => return refused(StatusCode::CONFLICT, "coach_linked"),
        Ok(None) => return refused(StatusCode::NOT_FOUND, "coach_unknown"),
        Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    };
    // Who is no admin is refused by `register`, and told nothing of the users
    let admin = ctx.actor().user().is_some_and(|user| user.is_admin);
    if admin && !new_person {
        match ctx.users().list(None).await {
            Ok(users) if users.iter().any(|user| same_name(&user.name, &name)) => {
                return refused(StatusCode::CONFLICT, "name_exists");
            }
            Ok(_) => {}
            Err(error) => return error.into_response(),
        }
    }
    let user = match ctx.users().register(&name).await {
        Ok(user) => user,
        Err(error) => return error.into_response(),
    };
    match set(ctx.db(), team, coach, Some(user)).await {
        Ok(true) => match audited(&ctx, "teams.coach.linked", team, coach).await {
            done if done.status() == StatusCode::NO_CONTENT => {
                (StatusCode::CREATED, Json(json!({ "id": user }))).into_response()
            }
            failed => failed,
        },
        Ok(false) => refused(StatusCode::NOT_FOUND, "coach_unknown"),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

/// `DELETE /admin/teams/{id}/coaches/{coach}/user`: takes a link away. A coach
/// who was made of the user has nothing left, and goes with it.
pub async fn unlink(ctx: Ctx, Path((team, coach)): Path<(i64, i64)>) -> Response {
    let deleted =
        sqlx::query("DELETE FROM teams.coach WHERE id = $1 AND team_id = $2 AND name IS NULL")
            .bind(coach)
            .bind(team)
            .execute(ctx.db())
            .await;
    match deleted {
        Ok(done) if done.rows_affected() > 0 => {
            return audited(&ctx, "teams.coach.deleted", team, coach).await;
        }
        Ok(_) => {}
        Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
    match set(ctx.db(), team, coach, None).await {
        Ok(true) => audited(&ctx, "teams.coach.unlinked", team, coach).await,
        Ok(false) => refused(StatusCode::NOT_FOUND, "coach_unknown"),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

/// Removes the links of a user whose account is being deleted (ADR 0037 §5).
/// A coach who was made of the user has nothing left, and goes too.
pub async fn forget(db: &mut PgConnection, user: UserId) -> DeletionResult {
    for statement in [
        "DELETE FROM teams.coach WHERE user_id = $1 AND name IS NULL",
        "UPDATE teams.coach SET user_id = NULL WHERE user_id = $1",
    ] {
        sqlx::query(statement)
            .bind(user)
            .execute(&mut *db)
            .await
            .map_err(|error| error.to_string())?;
    }
    Ok(())
}

/// Links the coach of the team to the user, or to nobody; false when the team
/// has no such coach.
async fn set(
    db: &PgPool,
    team: i64,
    coach: i64,
    user: Option<UserId>,
) -> Result<bool, sqlx::Error> {
    let done = sqlx::query(
        "UPDATE teams.coach SET user_id = $3, unlinked = $3::bigint IS NULL
         WHERE id = $1 AND team_id = $2",
    )
    .bind(coach)
    .bind(team)
    .bind(user)
    .execute(db)
    .await?;
    Ok(done.rows_affected() > 0)
}

/// `204` when what was done with a link is in the audit log, with ids alone.
async fn audited(ctx: &Ctx, action: &str, team: i64, coach: i64) -> Response {
    let target = coach.to_string();
    let done = ctx
        .audit(action, Some(("coach", &target)), json!({ "team": team }))
        .await;
    match done {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}
