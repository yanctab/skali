//! The teams a user leads, set for one user at a time: the route and its
//! queries. It is the same link as on the Teams tab, seen from the user.

use skali_module_api::axum::extract::rejection::JsonRejection;
use skali_module_api::axum::extract::Path;
use skali_module_api::axum::http::StatusCode;
use skali_module_api::axum::response::{IntoResponse, Response};
use skali_module_api::axum::Json;
use skali_module_api::serde::Deserialize;
use skali_module_api::serde_json::json;
use skali_module_api::sqlx::{self, PgPool};
use skali_module_api::{Ctx, UserId};

use crate::api::{refused, tidied};
use crate::links;

/// The active teams the user is to lead: those, and no other.
#[derive(Deserialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Led {
    teams: Vec<i64>,
}

/// What was done to a coach, as the audit log names it.
struct Done {
    action: &'static str,
    team: i64,
    coach: i64,
}

/// `PUT /admin/users/{user}/teams`.
pub async fn set(
    ctx: Ctx,
    Path(user): Path<UserId>,
    body: Result<Json<Led>, JsonRejection>,
) -> Response {
    let Ok(Json(Led { teams })) = body else {
        return refused(StatusCode::BAD_REQUEST, "teams_invalid");
    };
    let name = match links::users(&ctx).await {
        Ok(mut users) => match users.remove(&user) {
            Some(user) => tidied(&user.name),
            None => return refused(StatusCode::BAD_REQUEST, "user_unknown"),
        },
        Err(error) => return error.into_response(),
    };
    let done = match write(ctx.db(), user, &name, &teams).await {
        Ok(Some(done)) => done,
        Ok(None) => return refused(StatusCode::NOT_FOUND, "team_unknown"),
        Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    };
    for Done {
        action,
        team,
        coach,
    } in done
    {
        let target = coach.to_string();
        let audited = ctx
            .audit(action, Some(("coach", &target)), json!({ "team": team }))
            .await;
        if audited.is_err() {
            return StatusCode::INTERNAL_SERVER_ERROR.into_response();
        }
    }
    StatusCode::NO_CONTENT.into_response()
}

/// Makes the user a coach of the `led` teams and of no other active one. A
/// team gets a new coach, of the user alone, only when none of it has their
/// `name`. None when one
/// of `led` is no active team, and then nothing is changed.
async fn write(
    db: &PgPool,
    user: UserId,
    name: &str,
    led: &[i64],
) -> Result<Option<Vec<Done>>, sqlx::Error> {
    let mut transaction = db.begin().await?;
    let active: Vec<i64> =
        sqlx::query_scalar("SELECT id FROM teams.team WHERE status = 'active' ORDER BY id")
            .fetch_all(&mut *transaction)
            .await?;
    if led.iter().any(|team| !active.contains(team)) {
        return Ok(None);
    }
    let mut done = Vec::new();
    for team in active {
        let coaches: Vec<(i64, Option<String>, Option<UserId>)> = sqlx::query_as(
            "SELECT id, name, user_id FROM teams.coach
             WHERE team_id = $1 ORDER BY origin = 'manual', position, id FOR UPDATE",
        )
        .bind(team)
        .fetch_all(&mut *transaction)
        .await?;
        let linked = coaches.iter().filter(|coach| coach.2 == Some(user));
        let mut record = |action, coach| {
            done.push(Done {
                action,
                team,
                coach,
            });
        };
        if !led.contains(&team) {
            // A coach made of the user has nothing left; a name stays
            for &(id, ref own, _) in linked {
                if own.is_none() {
                    sqlx::query("DELETE FROM teams.coach WHERE id = $1")
                        .bind(id)
                        .execute(&mut *transaction)
                        .await?;
                    record("teams.coach.deleted", id);
                } else {
                    sqlx::query(
                        "UPDATE teams.coach SET user_id = NULL, unlinked = true WHERE id = $1",
                    )
                    .bind(id)
                    .execute(&mut *transaction)
                    .await?;
                    record("teams.coach.unlinked", id);
                }
            }
            continue;
        }
        if linked.count() > 0 {
            continue;
        }
        let named = coaches.iter().find(|coach| {
            let own = coach.1.as_deref();
            coach.2.is_none() && own.is_some_and(|own| links::same_name(own, name))
        });
        let id = match named {
            Some(&(id, ..)) => {
                sqlx::query("UPDATE teams.coach SET user_id = $2, unlinked = false WHERE id = $1")
                    .bind(id)
                    .bind(user)
                    .execute(&mut *transaction)
                    .await?;
                id
            }
            None => {
                let id = sqlx::query_scalar(
                    "INSERT INTO teams.coach (team_id, role, origin, position, user_id)
                     VALUES ($1, '', 'manual', 0, $2) RETURNING id",
                )
                .bind(team)
                .bind(user)
                .fetch_one(&mut *transaction)
                .await?;
                record("teams.coach.added", id);
                id
            }
        };
        record("teams.coach.linked", id);
    }
    transaction.commit().await?;
    Ok(Some(done))
}
