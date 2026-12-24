//! The routes of the `games` module, served under `/api/modules/games`.
//! The work is in functions that take a [`Ctx`] and return a result.

use std::collections::HashSet;
use std::future::Future;

use chrono::{DateTime, Datelike, NaiveDate, Utc};
use chrono_tz::Tz;
use skali_module_api::axum::extract::rejection::{JsonRejection, QueryRejection};
use skali_module_api::axum::extract::{Path, Query};
use skali_module_api::axum::http::StatusCode;
use skali_module_api::axum::response::{IntoResponse, Response};
use skali_module_api::axum::Json;
use skali_module_api::serde::{Deserialize, Serialize};
use skali_module_api::serde_json::json;
use skali_module_api::{sqlx, Ctx};

use crate::games::{list_games, Filter, Listed, Stored};
use crate::repo::Removed;
use crate::season::{Half, Season, SyncDate, YEARS};
use crate::source::{Invalid, Source, Status};
use crate::sync::{self, By, Counts, Outcome, Preview, Run, SyncError, Trigger};
use crate::{fetch, repo};

/// What an admin picks to make a season.
#[derive(Debug, Deserialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct NewSeason {
    pub half: Half,
    pub year: i32,
    pub name: String,
}

/// The half year the form of a new season has picked.
#[derive(Debug, Deserialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Pick {
    pub half: Half,
    pub year: i32,
}

/// Why a season was not created.
#[derive(Debug)]
pub enum CreateError {
    /// The name is blank.
    NameEmpty,
    /// Another season has the name.
    NameTaken,
    /// No season can be in that year.
    YearInvalid,
    Database,
    /// The season was created, but the audit log could not be written.
    NotAudited,
}

/// Why the source of a season was not saved.
#[derive(Debug)]
pub enum SourceError {
    /// The settings are not accepted.
    Invalid(Invalid),
    /// No season has that id.
    SeasonUnknown,
    Database,
    /// The source was saved, but the audit log could not be written.
    NotAudited,
}

/// Why a season was not deleted.
#[derive(Debug)]
pub enum RemoveError {
    /// No season has that id.
    SeasonUnknown,
    /// A sync of the season is running.
    SyncRunning,
    Database,
    /// The season is deleted, but the audit log could not be written.
    NotAudited,
}

/// The dates a season is to sync on.
#[derive(Debug, Deserialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct NewDates {
    pub dates: Vec<NaiveDate>,
}

/// Why the sync dates of a season were not saved.
#[derive(Debug)]
pub enum DatesError {
    /// A date is in no year a season can be in.
    Invalid,
    /// A date is given more than once.
    Twice,
    /// No season has that id.
    SeasonUnknown,
    Database,
    /// The dates were saved, but the audit log could not be written.
    NotAudited,
}

/// Replaces the dates a season is planned to sync on; done ones stay.
pub async fn set_sync_dates(
    ctx: &Ctx,
    id: i64,
    dates: Vec<NaiveDate>,
) -> Result<Season, DatesError> {
    if !dates.iter().all(|date| YEARS.contains(&date.year())) {
        return Err(DatesError::Invalid);
    }
    if dates.iter().collect::<HashSet<_>>().len() < dates.len() {
        return Err(DatesError::Twice);
    }
    let season = repo::set_sync_dates(ctx.db(), id, &dates)
        .await
        .map_err(|_| DatesError::Database)?
        .ok_or(DatesError::SeasonUnknown)?;
    let id = season.id.to_string();
    ctx.audit("games.season.dates_set", Some(("season", &id)), json!({}))
        .await
        .map_err(|_| DatesError::NotAudited)?;
    Ok(season)
}

/// Saves where the games of a season come from.
pub async fn set_source(ctx: &Ctx, id: i64, source: Source) -> Result<Season, SourceError> {
    let source = source.checked().map_err(SourceError::Invalid)?;
    let season = repo::set_source(ctx.db(), id, &source)
        .await
        // The database's message is dropped: it can quote the settings
        .map_err(|_| SourceError::Database)?
        .ok_or(SourceError::SeasonUnknown)?;
    // The kind only: the settings can carry a private key
    let id = season.id.to_string();
    let details = json!({ "source": source.kind() });
    ctx.audit("games.season.source_set", Some(("season", &id)), details)
        .await
        .map_err(|_| SourceError::NotAudited)?;
    Ok(season)
}

/// Deletes a season with everything stored for it, for good.
pub async fn remove_season(ctx: &Ctx, id: i64) -> Result<Removed, RemoveError> {
    let not_deleted = |_: sqlx::Error| RemoveError::Database;
    let mut transaction = ctx.db().begin().await.map_err(not_deleted)?;
    // A sync's lock, not waited for: a sync can fetch for a minute
    if !repo::lock_sync(&mut transaction, id)
        .await
        .map_err(not_deleted)?
    {
        return Err(RemoveError::SyncRunning);
    }
    let removed = repo::delete_season(&mut transaction, id)
        .await
        .map_err(not_deleted)?
        .ok_or(RemoveError::SeasonUnknown)?;
    transaction.commit().await.map_err(not_deleted)?;
    let id = removed.id.to_string();
    let details = json!({ "name": removed.name, "games": removed.games });
    ctx.audit("games.season.deleted", Some(("season", &id)), details)
        .await
        .map_err(|_| RemoveError::NotAudited)?;
    Ok(removed)
}

/// Every season, the latest first.
pub async fn seasons(ctx: &Ctx) -> Result<Vec<Season>, sqlx::Error> {
    repo::list(ctx.db()).await
}

/// What a sync of a season would change now; nothing is written, not to the
/// audit log either.
pub async fn preview_sync(
    ctx: &Ctx,
    season: &Season,
    feed: impl Future<Output = Result<Vec<u8>, String>>,
    confirmed: bool,
) -> Result<Preview, SyncError> {
    sync::preview(ctx.db(), season, feed, confirmed, Utc::now()).await
}

/// Why a sync started by a user did not end as it should.
#[derive(Debug)]
pub enum SyncSeasonError {
    Sync(SyncError),
    /// The run was logged, but the audit log could not be written.
    NotAudited,
}

/// Syncs a season for the user of `ctx`, who goes into the run and the audit
/// log by id.
pub async fn sync_season(
    ctx: &Ctx,
    season: &Season,
    trigger: Trigger,
    feed: impl Future<Output = Result<Vec<u8>, String>>,
    confirmed: bool,
) -> Result<Run, SyncSeasonError> {
    let by = By {
        trigger,
        actor: ctx.actor().user().map(|user| user.id),
        confirmed,
    };
    let run = sync::sync(ctx.db(), season, feed, by, Utc::now())
        .await
        .map_err(SyncSeasonError::Sync)?;
    let id = season.id.to_string();
    let details = json!({ "run": run.id, "result": run.result });
    ctx.audit("games.season.synced", Some(("season", &id)), details)
        .await
        .map_err(|_| SyncSeasonError::NotAudited)?;
    Ok(run)
}

/// The calendar of a season's source, fetched when the sync reads it.
pub fn fetched(season: &Season) -> impl Future<Output = Result<Vec<u8>, String>> {
    let url = season
        .source
        .as_ref()
        .map(|source| source.url().to_string());
    async move {
        // The sync has refused a season without a source before it gets here
        let url = url.ok_or("the season has no source")?;
        fetch::calendar(&url).await
    }
}

/// A season as the sync page lists it: of its source, only that there is one.
#[derive(Debug, Serialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct SyncableSeason {
    #[serde(flatten)]
    pub season: ListedSeason,
    pub source_set: bool,
}

/// Every season, the latest first, as the one who syncs may see it.
pub async fn syncable_seasons(ctx: &Ctx) -> Result<Vec<SyncableSeason>, sqlx::Error> {
    let seasons = seasons(ctx).await?;
    Ok(seasons
        .into_iter()
        .map(|season| SyncableSeason {
            source_set: season.source.is_some(),
            season: ListedSeason::from(season),
        })
        .collect())
}

/// The stored games that match, the earliest first.
pub async fn games(ctx: &Ctx, filter: &Filter) -> Result<Vec<Stored>, sqlx::Error> {
    list_games(ctx.db(), filter).await
}

/// The filters of the read API as a caller writes them. An empty one is
/// not given.
#[derive(Debug, Default, Deserialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Asked {
    /// The name of a season.
    pub season: Option<String>,
    pub team: Option<String>,
    /// A day as `2027-08-31`.
    pub from: Option<String>,
    pub to: Option<String>,
    /// `scheduled` or `cancelled`.
    pub status: Option<String>,
}

/// Why a reader got no games.
#[derive(Debug)]
pub enum ReadError {
    DateInvalid,
    StatusInvalid,
    /// No season has that name.
    SeasonUnknown,
    Database,
}

/// The games a reader asked for, the earliest first. A team without games is
/// not an error: teams are only known by their games.
pub async fn read_games(ctx: &Ctx, asked: Asked) -> Result<Vec<Listed>, ReadError> {
    let given = |value: Option<String>| value.filter(|value| !value.is_empty());
    let day = |value: Option<String>| {
        given(value)
            .map(|value| {
                value
                    .parse::<NaiveDate>()
                    .ok()
                    // Years the database can compare with
                    .filter(|day| (1..=9999).contains(&day.year()))
                    .ok_or(ReadError::DateInvalid)
            })
            .transpose()
    };
    let mut filter = Filter {
        season: None,
        team: given(asked.team),
        from: day(asked.from)?,
        to: day(asked.to)?,
        status: match given(asked.status).as_deref() {
            None => None,
            Some("scheduled") => Some(Status::Scheduled),
            Some("cancelled") => Some(Status::Cancelled),
            Some(_) => return Err(ReadError::StatusInvalid),
        },
    };
    if let Some(name) = given(asked.season) {
        let seasons = seasons(ctx).await.map_err(|_| ReadError::Database)?;
        let season = seasons.into_iter().find(|season| season.name == name);
        filter.season = Some(season.ok_or(ReadError::SeasonUnknown)?.id);
    }
    let games = games(ctx, &filter).await.map_err(|_| ReadError::Database)?;
    Ok(games.into_iter().map(Listed::from).collect())
}

/// A season as the read API answers it: nothing of its source or its sync.
#[derive(Debug, Serialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct ListedSeason {
    pub id: i64,
    pub name: String,
    pub starts_on: NaiveDate,
    pub ends_on: NaiveDate,
}

/// Every season, the latest first, as a reader may see it.
pub async fn read_seasons(ctx: &Ctx) -> Result<Vec<ListedSeason>, sqlx::Error> {
    let seasons = seasons(ctx).await?;
    Ok(seasons.into_iter().map(ListedSeason::from).collect())
}

impl From<Season> for ListedSeason {
    fn from(season: Season) -> Self {
        ListedSeason {
            id: season.id,
            name: season.name,
            starts_on: season.starts_on,
            ends_on: season.ends_on,
        }
    }
}

/// The log of a season's syncs, the latest first; no more than `latest` of
/// them when it is given.
pub async fn runs(ctx: &Ctx, season_id: i64, latest: Option<i64>) -> Result<Vec<Run>, sqlx::Error> {
    repo::runs(ctx.db(), season_id, latest).await
}

/// The settings of a source as the one who syncs sees them. The calendar
/// address is not one of them: it can carry a private key.
#[derive(Debug, Serialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct ShownSource {
    pub kind: &'static str,
    pub team_suffix: String,
    pub cup_words: Vec<String>,
    pub timezone: String,
}

/// A run as the sync page lists it: not who started it.
#[derive(Debug, Serialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct ListedRun {
    pub id: i64,
    pub trigger: String,
    /// In the timezone of the season's source.
    pub started_at: DateTime<Tz>,
    pub finished_at: DateTime<Tz>,
    pub result: Outcome,
    #[serde(flatten)]
    pub counts: Counts,
    pub error: Option<String>,
}

/// Whether a season is current: what it syncs from, when it is planned to and
/// how the last syncs ended.
#[derive(Debug, Serialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct SeasonStatus {
    #[serde(flatten)]
    pub season: ListedSeason,
    pub source: Option<ShownSource>,
    pub sync_dates: Vec<SyncDate>,
    /// The latest first.
    pub runs: Vec<ListedRun>,
}

/// How many runs the sync page shows.
const SHOWN_RUNS: i64 = 10;

/// The status of the season with that id; none when there is no such season.
pub async fn season_status(ctx: &Ctx, id: i64) -> Result<Option<SeasonStatus>, sqlx::Error> {
    let Some(mut season) = seasons(ctx)
        .await?
        .into_iter()
        .find(|season| season.id == id)
    else {
        return Ok(None);
    };
    let timezone = timezone_of(&season);
    let runs = runs(ctx, id, Some(SHOWN_RUNS)).await?;
    let source = season.source.take().map(|source| {
        let kind = source.kind();
        // Field by field, so that a new setting is not shown by itself
        let Source::Svenskalag(settings) = source;
        ShownSource {
            kind,
            team_suffix: settings.team_suffix,
            cup_words: settings.cup_words,
            timezone: settings.timezone,
        }
    });
    Ok(Some(SeasonStatus {
        source,
        sync_dates: std::mem::take(&mut season.sync_dates),
        runs: runs
            .into_iter()
            .map(|run| listed_run(run, timezone))
            .collect(),
        season: ListedSeason::from(season),
    }))
}

/// The timezone a season's times are told in.
pub fn timezone_of(season: &Season) -> Tz {
    season
        .source
        .as_ref()
        .and_then(Source::timezone)
        .unwrap_or(chrono_tz::Europe::Stockholm)
}

fn listed_run(run: Run, timezone: Tz) -> ListedRun {
    ListedRun {
        id: run.id,
        trigger: run.trigger,
        started_at: run.started_at.with_timezone(&timezone),
        finished_at: run.finished_at.with_timezone(&timezone),
        result: run.result,
        counts: run.counts,
        error: run.error,
    }
}

/// The date in Sweden, by which planned syncs are counted.
pub(crate) fn today() -> NaiveDate {
    Utc::now()
        .with_timezone(&chrono_tz::Europe::Stockholm)
        .date_naive()
}

/// Creates a season with the dates of its half year.
pub async fn create_season(ctx: &Ctx, new: NewSeason) -> Result<Season, CreateError> {
    let name = new.name.trim();
    if name.is_empty() {
        return Err(CreateError::NameEmpty);
    }
    let dates = new.half.dates(new.year).ok_or(CreateError::YearInvalid)?;
    let sync_dates = new.half.default_sync_dates(new.year, today());
    let season = repo::insert(ctx.db(), name, new.half, new.year, dates, &sync_dates)
        .await
        .map_err(|error| match error.as_database_error() {
            Some(error) if error.is_unique_violation() => CreateError::NameTaken,
            _ => CreateError::Database,
        })?;
    // Ids only: the log holds no names (ADR 0016)
    let id = season.id.to_string();
    ctx.audit("games.season.created", Some(("season", &id)), json!({}))
        .await
        .map_err(|_| CreateError::NotAudited)?;
    Ok(season)
}

/// `GET /games?season=&team=&from=&to=&status=`.
pub async fn read(ctx: Ctx, asked: Result<Query<Asked>, QueryRejection>) -> Response {
    let Ok(Query(asked)) = asked else {
        return refused(StatusCode::BAD_REQUEST, "query_invalid");
    };
    match read_games(&ctx, asked).await {
        Ok(games) => Json(json!({ "games": games })).into_response(),
        Err(ReadError::DateInvalid) => refused(StatusCode::BAD_REQUEST, "date_invalid"),
        Err(ReadError::StatusInvalid) => refused(StatusCode::BAD_REQUEST, "status_invalid"),
        Err(ReadError::SeasonUnknown) => refused(StatusCode::NOT_FOUND, "season_unknown"),
        Err(ReadError::Database) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

/// `GET /seasons`.
pub async fn read_season_list(ctx: Ctx) -> Response {
    match read_seasons(&ctx).await {
        Ok(seasons) => Json(json!({ "seasons": seasons })).into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

/// `GET /sync/seasons`: with whether the caller is an admin, for the page to
/// link to the settings.
pub async fn sync_list(ctx: Ctx) -> Response {
    let is_admin = ctx.actor().user().is_some_and(|user| user.is_admin);
    match syncable_seasons(&ctx).await {
        Ok(seasons) => Json(json!({ "seasons": seasons, "is_admin": is_admin })).into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

/// `GET /sync/seasons/{id}`.
pub async fn sync_status(ctx: Ctx, Path(id): Path<i64>) -> Response {
    match season_status(&ctx, id).await {
        Ok(Some(status)) => Json(status).into_response(),
        Ok(None) => refused(StatusCode::NOT_FOUND, "season_unknown"),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

/// The body of Sync now.
#[derive(Debug, Deserialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct SyncNow {
    /// The user has said that many games may be deleted.
    pub confirm: bool,
}

/// `POST /sync/seasons/{id}`: fetches the season's calendar and syncs it.
pub async fn sync_now(ctx: Ctx, Path(id): Path<i64>, Json(asked): Json<SyncNow>) -> Response {
    let Ok(seasons) = seasons(&ctx).await else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    let Some(season) = seasons.into_iter().find(|season| season.id == id) else {
        return refused(StatusCode::NOT_FOUND, "season_unknown");
    };
    let timezone = timezone_of(&season);
    // A task of its own: a closed page drops the request, and the sync must
    // still come to its end, logged and audited
    let done = tokio::spawn(async move {
        let feed = fetched(&season);
        sync_season(&ctx, &season, Trigger::Manual, feed, asked.confirm).await
    });
    match done.await {
        // Also a run that failed or stopped: the body says how it ended
        Ok(Ok(run)) => Json(listed_run(run, timezone)).into_response(),
        Ok(Err(SyncSeasonError::Sync(SyncError::AlreadyRunning))) => {
            refused(StatusCode::CONFLICT, "sync_running")
        }
        Ok(Err(SyncSeasonError::Sync(SyncError::SeasonUnknown))) => {
            refused(StatusCode::NOT_FOUND, "season_unknown")
        }
        Ok(Err(SyncSeasonError::Sync(SyncError::NoSource))) => {
            refused(StatusCode::BAD_REQUEST, "no_source")
        }
        _ => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

/// `GET /admin/seasons`.
pub async fn list(ctx: Ctx) -> Response {
    match seasons(&ctx).await {
        Ok(seasons) => Json(json!({ "seasons": seasons })).into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

/// `GET /admin/seasons/defaults?half=&year=`: what a season of that half
/// year is called unless the admin says otherwise, and its dates.
pub async fn defaults(Query(pick): Query<Pick>) -> Response {
    let Some((starts_on, ends_on)) = pick.half.dates(pick.year) else {
        return refused(StatusCode::BAD_REQUEST, "year_invalid");
    };
    let name = pick.half.default_name(pick.year);
    Json(json!({ "name": name, "starts_on": starts_on, "ends_on": ends_on })).into_response()
}

/// `POST /admin/seasons`.
pub async fn create(ctx: Ctx, Json(new): Json<NewSeason>) -> Response {
    match create_season(&ctx, new).await {
        Ok(season) => (StatusCode::CREATED, Json(season)).into_response(),
        Err(CreateError::NameEmpty) => refused(StatusCode::BAD_REQUEST, "name_empty"),
        Err(CreateError::NameTaken) => refused(StatusCode::CONFLICT, "name_taken"),
        Err(CreateError::YearInvalid) => refused(StatusCode::BAD_REQUEST, "year_invalid"),
        Err(CreateError::Database | CreateError::NotAudited) => {
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}

/// `PUT /admin/seasons/{id}/source`.
pub async fn put_source(
    ctx: Ctx,
    Path(id): Path<i64>,
    body: Result<Json<Source>, JsonRejection>,
) -> Response {
    // Not axum's own refusal, which repeats the value it could not read
    let Ok(Json(source)) = body else {
        return refused(StatusCode::BAD_REQUEST, "source_invalid");
    };
    match set_source(&ctx, id, source).await {
        Ok(season) => Json(season).into_response(),
        Err(SourceError::Invalid(Invalid::UrlNotHttps)) => {
            refused(StatusCode::BAD_REQUEST, "url_not_https")
        }
        Err(SourceError::Invalid(Invalid::TimezoneUnknown)) => {
            refused(StatusCode::BAD_REQUEST, "timezone_unknown")
        }
        Err(SourceError::SeasonUnknown) => refused(StatusCode::NOT_FOUND, "season_unknown"),
        Err(SourceError::Database | SourceError::NotAudited) => {
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}

/// `PUT /admin/seasons/{id}/dates`.
pub async fn put_dates(
    ctx: Ctx,
    Path(id): Path<i64>,
    body: Result<Json<NewDates>, JsonRejection>,
) -> Response {
    let Ok(Json(new)) = body else {
        return refused(StatusCode::BAD_REQUEST, "date_invalid");
    };
    match set_sync_dates(&ctx, id, new.dates).await {
        Ok(season) => Json(season).into_response(),
        Err(DatesError::Invalid) => refused(StatusCode::BAD_REQUEST, "date_invalid"),
        Err(DatesError::Twice) => refused(StatusCode::BAD_REQUEST, "date_twice"),
        Err(DatesError::SeasonUnknown) => refused(StatusCode::NOT_FOUND, "season_unknown"),
        Err(DatesError::Database | DatesError::NotAudited) => {
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}

/// `DELETE /admin/seasons/{id}`.
pub async fn delete(ctx: Ctx, Path(id): Path<i64>) -> Response {
    match remove_season(&ctx, id).await {
        Ok(_) => StatusCode::NO_CONTENT.into_response(),
        Err(RemoveError::SeasonUnknown) => refused(StatusCode::NOT_FOUND, "season_unknown"),
        Err(RemoveError::SyncRunning) => refused(StatusCode::CONFLICT, "sync_running"),
        Err(RemoveError::Database | RemoveError::NotAudited) => {
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}

fn refused(status: StatusCode, reason: &'static str) -> Response {
    (status, Json(json!({ "reason": reason }))).into_response()
}
