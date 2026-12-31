//! The coaches and practices that an admin writes by hand: their routes and
//! queries. A sync leaves them alone, and what it reads cannot be changed here.

use skali_module_api::axum::extract::rejection::JsonRejection;
use skali_module_api::axum::extract::Path;
use skali_module_api::axum::http::StatusCode;
use skali_module_api::axum::response::{IntoResponse, Response};
use skali_module_api::axum::Json;
use skali_module_api::serde::Deserialize;
use skali_module_api::serde_json::json;
use skali_module_api::sqlx::types::chrono::NaiveTime;
use skali_module_api::sqlx::{self, PgPool};
use skali_module_api::{AuditError, Ctx, UserId};

use crate::api::{refused, tidied};
use crate::coaches::Coach;
use crate::links;
use crate::practices::{day_name, Practice};

/// A coach as an admin writes one.
#[derive(Deserialize, Default)]
#[serde(crate = "skali_module_api::serde", default)]
pub struct CoachBody {
    name: String,
    role: String,
    /// The user picked for the name; left out for a name alone, and for a
    /// change that leaves the link as it is.
    user: Option<UserId>,
}

/// A practice as an admin writes one.
#[derive(Deserialize, Default)]
#[serde(crate = "skali_module_api::serde", default)]
pub struct PracticeBody {
    /// In English, such as `monday`.
    weekday: String,
    /// Hours and minutes, such as `17:00`, as is `ends_at`.
    starts_at: String,
    ends_at: String,
    venue: String,
    note: String,
}

/// What is added by hand.
enum Entry {
    Coach(Coach, Option<UserId>),
    Practice(Practice),
}

#[derive(Clone, Copy)]
enum Kind {
    Coach,
    Practice,
}

impl Kind {
    /// What the kind is called in the audit log, and its table's name.
    fn name(self) -> &'static str {
        match self {
            Kind::Coach => "coach",
            Kind::Practice => "practice",
        }
    }
}

impl Entry {
    fn kind(&self) -> Kind {
        match self {
            Entry::Coach(..) => Kind::Coach,
            Entry::Practice(_) => Kind::Practice,
        }
    }

    /// Whether it is a coach with a picked user.
    fn links(&self) -> bool {
        matches!(self, Entry::Coach(_, Some(_)))
    }
}

/// The coach as they are stored, or why they are refused.
fn coach(body: Result<Json<CoachBody>, JsonRejection>) -> Result<Entry, &'static str> {
    let Ok(Json(body)) = body else {
        return Err("coach_invalid");
    };
    let coach = Coach {
        name: tidied(&body.name),
        role: tidied(&body.role),
    };
    match coach.name.is_empty() {
        true => Err("name_empty"),
        false => Ok(Entry::Coach(coach, body.user)),
    }
}

/// The practice as it is stored, or why it is refused.
fn practice(body: Result<Json<PracticeBody>, JsonRejection>) -> Result<Entry, &'static str> {
    let Ok(Json(body)) = body else {
        return Err("practice_invalid");
    };
    let weekday = (1..=7)
        .find(|number| day_name(*number).eq_ignore_ascii_case(&body.weekday))
        .ok_or("weekday_unknown")?;
    // As the pages give a time, so that two of them can be compared as texts
    let clock = |time: &str| {
        let time = NaiveTime::parse_from_str(time, "%H:%M").ok()?;
        Some(time.format("%H:%M").to_string())
    };
    let starts_at = clock(&body.starts_at).ok_or("start_invalid")?;
    let ends_at = clock(&body.ends_at).ok_or("end_invalid")?;
    if starts_at >= ends_at {
        return Err("end_not_after_start");
    }
    Ok(Entry::Practice(Practice {
        weekday,
        starts_at,
        ends_at,
        venue: tidied(&body.venue),
        note: tidied(&body.note),
    }))
}

/// `POST /admin/teams/{id}/coaches`.
pub async fn add_coach(
    ctx: Ctx,
    Path(team): Path<i64>,
    body: Result<Json<CoachBody>, JsonRejection>,
) -> Response {
    add(&ctx, team, coach(body)).await
}

/// `POST /admin/teams/{id}/practices`.
pub async fn add_practice(
    ctx: Ctx,
    Path(team): Path<i64>,
    body: Result<Json<PracticeBody>, JsonRejection>,
) -> Response {
    add(&ctx, team, practice(body)).await
}

/// `PUT /admin/teams/{id}/coaches/{coach}`.
pub async fn change_coach(
    ctx: Ctx,
    Path((team, id)): Path<(i64, i64)>,
    body: Result<Json<CoachBody>, JsonRejection>,
) -> Response {
    change(&ctx, team, id, coach(body)).await
}

/// `PUT /admin/teams/{id}/practices/{practice}`.
pub async fn change_practice(
    ctx: Ctx,
    Path((team, id)): Path<(i64, i64)>,
    body: Result<Json<PracticeBody>, JsonRejection>,
) -> Response {
    change(&ctx, team, id, practice(body)).await
}

/// `DELETE /admin/teams/{id}/coaches/{coach}`.
pub async fn delete_coach(ctx: Ctx, Path((team, id)): Path<(i64, i64)>) -> Response {
    delete(&ctx, Kind::Coach, team, id).await
}

/// `DELETE /admin/teams/{id}/practices/{practice}`.
pub async fn delete_practice(ctx: Ctx, Path((team, id)): Path<(i64, i64)>) -> Response {
    delete(&ctx, Kind::Practice, team, id).await
}

async fn add(ctx: &Ctx, team: i64, entry: Result<Entry, &'static str>) -> Response {
    let entry = match entry {
        Ok(entry) => entry,
        Err(reason) => return refused(StatusCode::BAD_REQUEST, reason),
    };
    if let Some(refusal) = unknown_user(ctx, &entry).await {
        return refusal;
    }
    match insert(ctx.db(), team, &entry).await {
        Ok(Some(id)) => match audit_entry(ctx, &entry, "added", team, id).await {
            Ok(()) => (StatusCode::CREATED, Json(json!({ "id": id }))).into_response(),
            Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
        },
        Ok(None) => not_added(ctx.db(), team).await,
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

async fn change(ctx: &Ctx, team: i64, id: i64, entry: Result<Entry, &'static str>) -> Response {
    let entry = match entry {
        Ok(entry) => entry,
        Err(reason) => return refused(StatusCode::BAD_REQUEST, reason),
    };
    if let Some(refusal) = unknown_user(ctx, &entry).await {
        return refusal;
    }
    // A name typed over a user's takes the link away
    let unlinks = match &entry {
        Entry::Coach(_, None) => match of_user_alone(ctx.db(), team, id).await {
            Ok(of_user_alone) => of_user_alone,
            Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
        },
        _ => false,
    };
    let done = update(ctx.db(), team, id, &entry).await;
    let changed = done_to(ctx, entry.kind(), "changed", team, id, done).await;
    let link = match (entry.links(), unlinks) {
        (true, _) => "linked",
        (false, true) => "unlinked",
        (false, false) => return changed,
    };
    if changed.status() != StatusCode::NO_CONTENT {
        return changed;
    }
    match audit(ctx, Kind::Coach, link, team, id).await {
        Ok(()) => changed,
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

/// The refusal of a coach whose picked user there is none of.
async fn unknown_user(ctx: &Ctx, entry: &Entry) -> Option<Response> {
    let Entry::Coach(_, Some(user)) = entry else {
        return None;
    };
    match links::users(ctx).await {
        Ok(users) if users.contains_key(user) => None,
        Ok(_) => Some(refused(StatusCode::BAD_REQUEST, "user_unknown")),
        Err(error) => Some(error.into_response()),
    }
}

/// Puts an entry that was written in the audit log, and the link it came with.
async fn audit_entry(
    ctx: &Ctx,
    entry: &Entry,
    what: &str,
    team: i64,
    id: i64,
) -> Result<(), AuditError> {
    audit(ctx, entry.kind(), what, team, id).await?;
    match entry.links() {
        true => audit(ctx, Kind::Coach, "linked", team, id).await,
        false => Ok(()),
    }
}

async fn delete(ctx: &Ctx, kind: Kind, team: i64, id: i64) -> Response {
    let table = kind.name();
    let done = sqlx::query(&format!(
        "DELETE FROM teams.{table} WHERE id = $1 AND team_id = $2 AND origin = 'manual'"
    ))
    .bind(id)
    .bind(team)
    .execute(ctx.db())
    .await
    .map(|done| done.rows_affected() > 0);
    done_to(ctx, kind, "deleted", team, id, done).await
}

/// The answer to a change or a delete, which was `done` to a manual entry or
/// to nothing.
async fn done_to(
    ctx: &Ctx,
    kind: Kind,
    what: &str,
    team: i64,
    id: i64,
    done: Result<bool, sqlx::Error>,
) -> Response {
    match done {
        Ok(true) => match audit(ctx, kind, what, team, id).await {
            Ok(()) => StatusCode::NO_CONTENT.into_response(),
            Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
        },
        Ok(false) => match exists(ctx.db(), kind, team, id).await {
            // It is there and was left as it is, so it is not a manual one
            Ok(true) => refused(StatusCode::CONFLICT, "entry_crawled"),
            Ok(false) => refused(
                StatusCode::NOT_FOUND,
                match kind {
                    Kind::Coach => "coach_unknown",
                    Kind::Practice => "practice_unknown",
                },
            ),
            Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
        },
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

/// Puts what was done in the audit log, with ids alone: nobody is named.
async fn audit(ctx: &Ctx, kind: Kind, what: &str, team: i64, id: i64) -> Result<(), AuditError> {
    let name = kind.name();
    let target = id.to_string();
    let action = format!("teams.{name}.{what}");
    ctx.audit(&action, Some((name, &target)), json!({ "team": team }))
        .await
}

/// Adds a manual entry to a team that is not removed, and gives its `id`.
async fn insert(db: &PgPool, team: i64, entry: &Entry) -> Result<Option<i64>, sqlx::Error> {
    let query = match entry {
        Entry::Coach(coach, user) => sqlx::query_scalar(
            "INSERT INTO teams.coach (team_id, name, role, origin, position, user_id)
             SELECT id, $2, $3, 'manual', 0, $4 FROM teams.team
             WHERE id = $1 AND status <> 'removed' RETURNING id",
        )
        .bind(team)
        // A picked user's name is shown, never stored (ADR 0016)
        .bind(user.is_none().then_some(&coach.name))
        .bind(&coach.role)
        .bind(user),
        Entry::Practice(practice) => sqlx::query_scalar(
            "INSERT INTO teams.practice
                 (team_id, weekday, starts_at, ends_at, venue, note, origin, position)
             SELECT id, $2, $3::time, $4::time, $5, $6, 'manual', 0 FROM teams.team
             WHERE id = $1 AND status <> 'removed' RETURNING id",
        )
        .bind(team)
        .bind(i16::from(practice.weekday))
        .bind(&practice.starts_at)
        .bind(&practice.ends_at)
        .bind(&practice.venue)
        .bind(&practice.note),
    };
    query.fetch_optional(db).await
}

/// Why nothing was added to a team: it is removed, so nobody would see what
/// was added, or there is none.
async fn not_added(db: &PgPool, team: i64) -> Response {
    let there = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM teams.team WHERE id = $1)")
        .bind(team)
        .fetch_one(db)
        .await;
    match there {
        Ok(true) => refused(StatusCode::CONFLICT, "team_removed"),
        Ok(false) => refused(StatusCode::NOT_FOUND, "team_unknown"),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

/// Whether the coach has no name of their own.
async fn of_user_alone(db: &PgPool, team: i64, id: i64) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM teams.coach
             WHERE id = $1 AND team_id = $2 AND name IS NULL)",
    )
    .bind(id)
    .bind(team)
    .fetch_one(db)
    .await
}

/// Writes over the manual entry with this `id` of the team, if there is one.
async fn update(db: &PgPool, team: i64, id: i64, entry: &Entry) -> Result<bool, sqlx::Error> {
    let query = match entry {
        // With a user picked the name stays as it was: theirs is never stored.
        // Without one, a coach who had only a user's name is the name alone
        Entry::Coach(coach, user) => sqlx::query(
            "UPDATE teams.coach SET role = $4,
                 name = CASE WHEN $5::bigint IS NULL THEN $3 ELSE name END,
                 user_id = CASE WHEN $5::bigint IS NOT NULL THEN $5
                     WHEN name IS NOT NULL THEN user_id END,
                 unlinked = $5::bigint IS NULL AND (unlinked OR name IS NULL)
             WHERE id = $1 AND team_id = $2 AND origin = 'manual'",
        )
        .bind(id)
        .bind(team)
        .bind(&coach.name)
        .bind(&coach.role)
        .bind(user),
        Entry::Practice(practice) => sqlx::query(
            "UPDATE teams.practice SET weekday = $3, starts_at = $4::time, ends_at = $5::time,
                 venue = $6, note = $7
             WHERE id = $1 AND team_id = $2 AND origin = 'manual'",
        )
        .bind(id)
        .bind(team)
        .bind(i16::from(practice.weekday))
        .bind(&practice.starts_at)
        .bind(&practice.ends_at)
        .bind(&practice.venue)
        .bind(&practice.note),
    };
    Ok(query.execute(db).await?.rows_affected() > 0)
}

async fn exists(db: &PgPool, kind: Kind, team: i64, id: i64) -> Result<bool, sqlx::Error> {
    let table = kind.name();
    sqlx::query_scalar(&format!(
        "SELECT EXISTS (SELECT 1 FROM teams.{table} WHERE id = $1 AND team_id = $2)"
    ))
    .bind(id)
    .bind(team)
    .fetch_one(db)
    .await
}
