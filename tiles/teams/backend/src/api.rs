//! The routes of the `teams` module, served under `/api/modules/teams`.

use chrono::Utc;
use skali_module_api::axum::extract::rejection::JsonRejection;
use skali_module_api::axum::extract::Path;
use skali_module_api::axum::http::StatusCode;
use skali_module_api::axum::response::{IntoResponse, Response};
use skali_module_api::axum::Json;
use skali_module_api::serde::Deserialize;
use skali_module_api::serde_json::json;
use skali_module_api::sqlx::{self, PgPool};
use skali_module_api::{AuditError, Ctx, UserId};
use url::Url;

use crate::repo::{Change, Keep, Removal, Restore};
use crate::source::Source;
use crate::sync::NotStarted;
use crate::{links, repo, run, source, sync, website};

/// The teams that are shown to those who have the `teams` tile.
pub async fn read_teams(ctx: &Ctx) -> Result<Vec<repo::Team>, sqlx::Error> {
    let teams = all_teams(ctx).await?.into_iter();
    Ok(teams
        .filter(|team| team.status == "active")
        .map(repo::AdminTeam::shown)
        .collect())
}

/// [`repo::all`], with a coach who has no name of their own named as their user
/// is now.
pub async fn all_teams(ctx: &Ctx) -> Result<Vec<repo::AdminTeam>, sqlx::Error> {
    let mut teams = repo::all(ctx.db()).await?;
    let ids: Vec<UserId> = teams
        .iter()
        .flat_map(|team| &team.coaches)
        .filter(|coach| coach.entry.from_user)
        .filter_map(|coach| coach.entry.user_id)
        .collect();
    let names = ctx.display_names(&ids).await?;
    for coach in teams.iter_mut().flat_map(|team| &mut team.coaches) {
        let Some(name) = coach.entry.user_id.and_then(|id| names.get(&id)) else {
            continue;
        };
        if coach.entry.from_user {
            coach.entry.coach.name.clone_from(name);
        }
    }
    Ok(teams)
}

/// `GET /teams`.
pub async fn teams(ctx: Ctx) -> Response {
    match read_teams(&ctx).await {
        Ok(teams) => Json(json!({ "teams": teams })).into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

/// `GET /admin/teams`: every team, removed ones too.
pub async fn admin_teams(ctx: Ctx) -> Response {
    let Ok(mut teams) = all_teams(&ctx).await else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    let users = match links::users(&ctx).await {
        Ok(users) => users,
        Err(error) => return error.into_response(),
    };
    for coach in teams.iter_mut().flat_map(|team| &mut team.coaches) {
        let id = coach.entry.user_id;
        coach.entry.user = id.and_then(|id| users.get(&id).cloned());
    }
    Json(json!({ "teams": teams })).into_response()
}

/// What an admin writes of a team that the website does not have.
#[derive(Deserialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct ManualTeam {
    name: String,
    /// Empty, or left out, for a team under no heading.
    #[serde(default)]
    group: String,
}

/// `POST /admin/teams`: adds a team by hand.
pub async fn add_team(ctx: Ctx, team: Result<Json<ManualTeam>, JsonRejection>) -> Response {
    let team = match checked(team) {
        Ok(team) => team,
        Err(reason) => return refused(StatusCode::BAD_REQUEST, reason),
    };
    match repo::add(ctx.db(), &team.name, &team.group).await {
        Ok(id) => match audit(&ctx, "teams.team.added", id).await {
            Ok(()) => (StatusCode::CREATED, Json(json!({ "id": id }))).into_response(),
            Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
        },
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

/// `PUT /admin/teams/{id}`: changes the name and group of a manual team.
pub async fn change_team(
    ctx: Ctx,
    Path(id): Path<i64>,
    team: Result<Json<ManualTeam>, JsonRejection>,
) -> Response {
    let team = match checked(team) {
        Ok(team) => team,
        Err(reason) => return refused(StatusCode::BAD_REQUEST, reason),
    };
    match repo::change(ctx.db(), id, &team.name, &team.group).await {
        Ok(Change::Done) => audited(&ctx, "teams.team.changed", id).await,
        Ok(Change::Crawled) => refused(StatusCode::CONFLICT, "team_crawled"),
        Ok(Change::Unknown) => refused(StatusCode::NOT_FOUND, "team_unknown"),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

/// The team as it is stored: without spaces around its texts and with one
/// between words, as a heading of the website is read. Or why it is refused.
fn checked(team: Result<Json<ManualTeam>, JsonRejection>) -> Result<ManualTeam, &'static str> {
    let Ok(Json(team)) = team else {
        return Err("team_invalid");
    };
    let team = ManualTeam {
        name: tidied(&team.name),
        group: tidied(&team.group),
    };
    match team.name.is_empty() {
        true => Err("name_empty"),
        false => Ok(team),
    }
}

/// Without spaces around it and with one between words.
pub fn tidied(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// `DELETE /admin/teams/{id}`: removes a crawled entry that is no team, or
/// deletes a manual team.
pub async fn remove_team(ctx: Ctx, Path(id): Path<i64>) -> Response {
    match repo::remove(ctx.db(), id).await {
        Ok(Removal::Removed) => audited(&ctx, "teams.team.removed", id).await,
        Ok(Removal::Deleted) => audited(&ctx, "teams.team.deleted", id).await,
        Ok(Removal::Unknown) => refused(StatusCode::NOT_FOUND, "team_unknown"),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

/// `POST /admin/teams/{id}/keep`: keeps a delisted team as a manual one.
pub async fn keep_team(ctx: Ctx, Path(id): Path<i64>) -> Response {
    match repo::keep(ctx.db(), id).await {
        Ok(Keep::Done) => audited(&ctx, "teams.team.kept", id).await,
        Ok(Keep::NotDelisted) => refused(StatusCode::CONFLICT, "team_not_delisted"),
        Ok(Keep::Unknown) => refused(StatusCode::NOT_FOUND, "team_unknown"),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

/// `POST /admin/teams/{id}/restore`: takes a removal back.
pub async fn restore_team(ctx: Ctx, Path(id): Path<i64>) -> Response {
    match repo::restore(ctx.db(), id).await {
        Ok(Restore::Done) => audited(&ctx, "teams.team.restored", id).await,
        Ok(Restore::NotRemoved) => refused(StatusCode::CONFLICT, "team_not_removed"),
        Ok(Restore::Unknown) => refused(StatusCode::NOT_FOUND, "team_unknown"),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

/// Puts what was done to a team in the audit log, its `id` alone: nobody is
/// named.
async fn audit(ctx: &Ctx, action: &str, id: i64) -> Result<(), AuditError> {
    let target = id.to_string();
    ctx.audit(action, Some(("team", &target)), json!({})).await
}

/// `204` when what was done to a team is in the audit log.
async fn audited(ctx: &Ctx, action: &str, id: i64) -> Response {
    match audit(ctx, action, id).await {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

/// `GET /admin/source`: the source, `null` when none is saved, what the form
/// starts from then, and how many teams another website's list would delist.
pub async fn get_source(ctx: Ctx) -> Response {
    let read = async {
        let saved = repo::load(ctx.db()).await?;
        Ok::<_, sqlx::Error>((saved, repo::crawled_count(ctx.db()).await?))
    };
    match read.await {
        Ok((saved, crawled_teams)) => Json(json!({
            "source": saved,
            "defaults": source::defaults(),
            "crawled_teams": crawled_teams
        }))
        .into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

/// The source as it is saved from the form.
#[derive(Deserialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct SavedSource {
    #[serde(flatten)]
    source: Source,
    /// The admin knows that the address is on another website.
    #[serde(default)]
    confirmed: bool,
}

/// `PUT /admin/source`: saves the source and gives it as saved. An address on
/// another website, whose list would delist the teams, has to be confirmed.
pub async fn put_source(ctx: Ctx, body: Result<Json<SavedSource>, JsonRejection>) -> Response {
    let Ok(Json(SavedSource { source, confirmed })) = body else {
        return refused(StatusCode::BAD_REQUEST, "source_invalid");
    };
    let source = match source.checked() {
        Ok(source) => source,
        Err(invalid) => return refused(StatusCode::BAD_REQUEST, invalid.reason()),
    };
    if !confirmed {
        match teams_left_behind(ctx.db(), &source).await {
            Ok(0) => {}
            Ok(crawled_teams) => {
                let why = json!({ "reason": "address_elsewhere", "crawled_teams": crawled_teams });
                return (StatusCode::CONFLICT, Json(why)).into_response();
            }
            Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
        }
    }
    if repo::save(ctx.db(), &source).await.is_err() {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    }
    if ctx
        .audit("teams.source.updated", None, json!({}))
        .await
        .is_err()
    {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    }
    Json(source).into_response()
}

/// How many teams the new address leaves behind: none while it is on the
/// website of the saved one.
async fn teams_left_behind(db: &PgPool, source: &Source) -> Result<i64, sqlx::Error> {
    let Some(saved) = repo::load(db).await? else {
        return Ok(0);
    };
    let parse = |address: &str| Url::parse(address).ok();
    match (parse(&saved.address), parse(&source.address)) {
        (Some(one), Some(other)) if website::same(&one, &other) => Ok(0),
        _ => repo::crawled_count(db).await,
    }
}

/// `POST /admin/sync`: starts a sync and answers at once.
pub async fn sync_now(ctx: Ctx) -> Response {
    match repo::load(ctx.db()).await {
        Ok(Some(_)) => {}
        Ok(None) => return refused(StatusCode::BAD_REQUEST, "no_source"),
        Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
    let by = ctx.actor().user().map(|user| user.id);
    let started = match sync::start(ctx.db(), by, false).await {
        Ok(started) => started,
        Err(NotStarted::AlreadyRunning) => return refused(StatusCode::CONFLICT, "sync_running"),
        Err(NotStarted::Refused(_)) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    };
    let id = started.run_id();
    if started.audit(&ctx).await.is_err() {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    }
    // A task of its own, which outlives the request. How it ends is on the
    // run's record
    tokio::spawn(async move {
        let _ = started.go(&ctx).await;
    });
    (StatusCode::ACCEPTED, Json(json!({ "run": id }))).into_response()
}

/// `GET /admin/runs`: the runs that are kept, the latest first, and the time
/// by the server's clock, which a run's elapsed time is counted to.
pub async fn runs(ctx: Ctx) -> Response {
    let named = async {
        let mut runs = run::history(ctx.db()).await?;
        run::name_starters(&ctx, &mut runs).await?;
        Ok::<_, sqlx::Error>(runs)
    };
    match named.await {
        Ok(runs) => Json(json!({ "now": Utc::now(), "runs": runs })).into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

pub fn refused(status: StatusCode, reason: &'static str) -> Response {
    (status, Json(json!({ "reason": reason }))).into_response()
}
