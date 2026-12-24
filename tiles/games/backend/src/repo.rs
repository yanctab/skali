//! The queries of the `games` module. Its tables are in the schema `games`.

use chrono::{DateTime, NaiveDate, Utc};
use skali_module_api::serde::Serialize;
use skali_module_api::serde_json;
use skali_module_api::sqlx::{
    self, postgres::PgRow, types::Json, PgConnection, PgExecutor, PgPool, Row,
};

use crate::season::{Half, Season, SyncDate, SyncStatus};
use crate::source::{Game, Source};
use crate::sync::{By, Counts, Outcome, Run};

const COLUMNS: &str = "id, name, half, year, starts_on, ends_on, source_kind, source_settings,
    (SELECT coalesce(jsonb_agg(to_jsonb(p) - 'season_id' ORDER BY p.date), '[]')
       FROM games.planned_sync p WHERE p.season_id = season.id) AS sync_dates,
    (SELECT count(*) FROM games.game g WHERE g.season_id = season.id) AS games";

fn season(row: PgRow) -> Result<Season, sqlx::Error> {
    let half = match row.try_get::<&str, _>("half")? {
        "spring" => Half::Spring,
        _ => Half::Autumn,
    };
    Ok(Season {
        id: row.try_get("id")?,
        name: row.try_get("name")?,
        half,
        year: row.try_get("year")?,
        starts_on: row.try_get("starts_on")?,
        ends_on: row.try_get("ends_on")?,
        source: source(&row)?,
        sync_dates: row.try_get::<Json<Vec<SyncDate>>, _>("sync_dates")?.0,
        games: row.try_get("games")?,
    })
}

/// The source of a season, stored as its kind and the settings beside it.
fn source(row: &PgRow) -> Result<Option<Source>, sqlx::Error> {
    let kind: Option<String> = row.try_get("source_kind")?;
    let settings: Option<Json<serde_json::Value>> = row.try_get("source_settings")?;
    let (Some(kind), Some(Json(mut source))) = (kind, settings) else {
        return Ok(None);
    };
    source["kind"] = kind.into();
    // Not serde's own message, which repeats the value it could not read
    serde_json::from_value(source)
        .map(Some)
        .map_err(|_| sqlx::Error::Decode("unreadable source settings".into()))
}

/// Every season, the latest first.
pub async fn list(db: &PgPool) -> Result<Vec<Season>, sqlx::Error> {
    let query = format!("SELECT {COLUMNS} FROM games.season ORDER BY starts_on DESC, name");
    let rows = sqlx::query(&query).fetch_all(db).await?;
    rows.into_iter().map(season).collect()
}

/// Adds a season with the dates it is planned to sync on, and returns it as
/// stored.
pub async fn insert(
    db: &PgPool,
    name: &str,
    half: Half,
    year: i32,
    (starts_on, ends_on): (NaiveDate, NaiveDate),
    sync_dates: &[NaiveDate],
) -> Result<Season, sqlx::Error> {
    let mut transaction = db.begin().await?;
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO games.season (name, half, year, starts_on, ends_on)
         VALUES ($1, $2, $3, $4, $5)
         RETURNING id",
    )
    .bind(name)
    .bind(half.as_str())
    .bind(year)
    .bind(starts_on)
    .bind(ends_on)
    .fetch_one(&mut *transaction)
    .await?;
    add_dates(&mut transaction, id, sync_dates).await?;
    // Read after the dates are in, so that it has them
    let season = get(&mut transaction, id).await?;
    transaction.commit().await?;
    Ok(season)
}

/// Plans a sync on each date that the season does not have yet.
async fn add_dates(
    db: &mut PgConnection,
    season_id: i64,
    dates: &[NaiveDate],
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO games.planned_sync (season_id, date)
         SELECT $1, unnest($2) ON CONFLICT DO NOTHING",
    )
    .bind(season_id)
    .bind(dates)
    .execute(db)
    .await?;
    Ok(())
}

/// Replaces the planned and failed syncs of a season with those on `dates`,
/// and returns the season; none when there is no season with that id. A date
/// that stays keeps its status, and a done one stays whatever is given.
pub async fn set_sync_dates(
    db: &PgPool,
    id: i64,
    dates: &[NaiveDate],
) -> Result<Option<Season>, sqlx::Error> {
    let mut transaction = db.begin().await?;
    // Locks the season, so that two changes of its dates do not mix
    let found =
        sqlx::query("UPDATE games.season SET updated_at = now() WHERE id = $1 RETURNING id")
            .bind(id)
            .fetch_optional(&mut *transaction)
            .await?;
    if found.is_none() {
        return Ok(None);
    }
    sqlx::query(
        "DELETE FROM games.planned_sync
         WHERE season_id = $1 AND status <> 'done' AND date <> ALL($2)",
    )
    .bind(id)
    .bind(dates)
    .execute(&mut *transaction)
    .await?;
    add_dates(&mut transaction, id, dates).await?;
    let season = get(&mut transaction, id).await?;
    transaction.commit().await?;
    Ok(Some(season))
}

/// Settles the planned syncs on `dates` with the run `run_id`, which went
/// through or did not. A date that is gone is not brought back, and a done
/// one stays as it is.
pub async fn settle_dates(
    db: &mut PgConnection,
    season_id: i64,
    dates: &[NaiveDate],
    (run_id, went_through): (i64, bool),
) -> Result<(), sqlx::Error> {
    let status = if went_through {
        SyncStatus::Done
    } else {
        SyncStatus::Failed
    };
    sqlx::query(
        "UPDATE games.planned_sync SET status = $3, run_id = $4
         WHERE season_id = $1 AND date = ANY($2) AND status <> 'done'",
    )
    .bind(season_id)
    .bind(dates)
    .bind(status.as_str())
    .bind(run_id)
    .execute(db)
    .await?;
    Ok(())
}

/// The season with that id.
async fn get(db: &mut PgConnection, id: i64) -> Result<Season, sqlx::Error> {
    let query = format!("SELECT {COLUMNS} FROM games.season WHERE id = $1");
    season(sqlx::query(&query).bind(id).fetch_one(db).await?)
}

/// Stores the source of a season and returns the season; none when there is
/// no season with that id.
pub async fn set_source(
    db: &PgPool,
    id: i64,
    source: &Source,
) -> Result<Option<Season>, sqlx::Error> {
    let mut settings =
        serde_json::to_value(source).map_err(|error| sqlx::Error::Encode(error.into()))?;
    // The kind has a column of its own
    let kind = settings
        .as_object_mut()
        .and_then(|settings| settings.remove("kind"))
        .and_then(|kind| kind.as_str().map(str::to_string))
        .ok_or_else(|| sqlx::Error::Encode("a source without a kind".into()))?;
    let query = format!(
        "UPDATE games.season SET source_kind = $2, source_settings = $3, updated_at = now()
         WHERE id = $1
         RETURNING {COLUMNS}"
    );
    let row = sqlx::query(&query)
        .bind(id)
        .bind(kind)
        .bind(Json(settings))
        .fetch_optional(db)
        .await?;
    row.map(season).transpose()
}

/// Stores a game the season did not have.
pub async fn insert_game(
    db: &mut PgConnection,
    season_id: i64,
    source: &str,
    game: &Game,
    now: DateTime<Utc>,
) -> Result<(), sqlx::Error> {
    let query = sqlx::query(
        "INSERT INTO games.game (kind, status, team, home, away, series, title, starts_at,
             ends_at, all_day, gathers_at, venue, source, source_ref, synced_at, season_id)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16)",
    );
    write_game(query, source, game, now)
        .bind(season_id)
        .execute(db)
        .await?;
    Ok(())
}

/// Replaces what is stored of the game with that id.
pub async fn update_game(
    db: &mut PgConnection,
    id: i64,
    source: &str,
    game: &Game,
    now: DateTime<Utc>,
) -> Result<(), sqlx::Error> {
    let query = sqlx::query(
        "UPDATE games.game SET kind = $1, status = $2, team = $3, home = $4, away = $5,
             series = $6, title = $7, starts_at = $8, ends_at = $9, all_day = $10,
             gathers_at = $11, venue = $12, source = $13, source_ref = $14, synced_at = $15
         WHERE id = $16",
    );
    write_game(query, source, game, now)
        .bind(id)
        .execute(db)
        .await?;
    Ok(())
}

type Query<'q> = sqlx::query::Query<'q, sqlx::Postgres, sqlx::postgres::PgArguments>;

/// The values of a game, as `$1` to `$15`.
fn write_game<'q>(
    query: Query<'q>,
    source: &'q str,
    game: &'q Game,
    now: DateTime<Utc>,
) -> Query<'q> {
    query
        .bind(game.kind.as_str())
        .bind(game.status.as_str())
        .bind(&game.team)
        .bind(&game.home)
        .bind(&game.away)
        .bind(&game.series)
        .bind(&game.title)
        .bind(game.starts_at.to_utc())
        .bind(game.ends_at.to_utc())
        .bind(game.all_day)
        .bind(game.gathers_at.to_utc())
        .bind(&game.venue)
        .bind(source)
        .bind(&game.source_ref)
        .bind(now)
}

pub async fn delete_games(db: &mut PgConnection, ids: &[i64]) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM games.game WHERE id = ANY($1)")
        .bind(ids)
        .execute(db)
        .await?;
    Ok(())
}

/// Writes a run to the log and returns it as stored.
pub async fn insert_run(
    db: impl PgExecutor<'_>,
    season_id: i64,
    by: By,
    (started_at, finished_at): (DateTime<Utc>, DateTime<Utc>),
    (result, counts, error): (Outcome, Counts, Option<&str>),
) -> Result<Run, sqlx::Error> {
    let row = sqlx::query(
        "INSERT INTO games.run (season_id, trigger, actor_user_id, started_at, finished_at,
             result, added, updated, cancelled, deleted, error)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
         RETURNING *",
    )
    .bind(season_id)
    .bind(by.trigger.as_str())
    .bind(by.actor)
    .bind(started_at)
    .bind(finished_at)
    .bind(result.as_str())
    .bind(counts.added)
    .bind(counts.updated)
    .bind(counts.cancelled)
    .bind(counts.deleted)
    .bind(error)
    .fetch_one(db)
    .await?;
    run(row)
}

fn run(row: PgRow) -> Result<Run, sqlx::Error> {
    Ok(Run {
        id: row.try_get("id")?,
        trigger: row.try_get("trigger")?,
        actor_user_id: row.try_get("actor_user_id")?,
        started_at: row.try_get("started_at")?,
        finished_at: row.try_get("finished_at")?,
        result: match row.try_get::<&str, _>("result")? {
            "ok" => Outcome::Ok,
            "stopped" => Outcome::Stopped,
            _ => Outcome::Failed,
        },
        counts: Counts {
            added: row.try_get("added")?,
            updated: row.try_get("updated")?,
            cancelled: row.try_get("cancelled")?,
            deleted: row.try_get("deleted")?,
        },
        error: row.try_get("error")?,
    })
}

/// Takes the lock on syncing a season until the transaction ends; false when
/// another has it.
pub async fn lock_sync(db: &mut PgConnection, season_id: i64) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar("SELECT pg_try_advisory_xact_lock(hashtextextended('games.sync', $1))")
        .bind(season_id)
        .fetch_one(db)
        .await
}

/// Whether there is a season with that id.
pub async fn season_exists(db: &mut PgConnection, id: i64) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM games.season WHERE id = $1)")
        .bind(id)
        .fetch_one(db)
        .await
}

/// The runs of a season, the latest first: all of them when `latest` is none.
pub async fn runs(
    db: &PgPool,
    season_id: i64,
    latest: Option<i64>,
) -> Result<Vec<Run>, sqlx::Error> {
    let query = "SELECT * FROM games.run WHERE season_id = $1 ORDER BY id DESC LIMIT $2";
    let rows = sqlx::query(query)
        .bind(season_id)
        .bind(latest)
        .fetch_all(db)
        .await?;
    rows.into_iter().map(run).collect()
}

/// A season that was deleted.
#[derive(Debug, Serialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Removed {
    pub id: i64,
    pub name: String,
    /// How many stored games went with it.
    pub games: i64,
}

/// Deletes a season in the transaction of `db`; its planned dates, games and
/// runs go with it. None when there is no season with that id.
///
/// The caller holds the season's sync lock, so that no sync adds a game
/// between the count and the deletion.
pub async fn delete_season(db: &mut PgConnection, id: i64) -> Result<Option<Removed>, sqlx::Error> {
    let name: Option<String> = sqlx::query_scalar("SELECT name FROM games.season WHERE id = $1")
        .bind(id)
        .fetch_optional(&mut *db)
        .await?;
    let Some(name) = name else {
        return Ok(None);
    };
    let games = sqlx::query_scalar("SELECT count(*) FROM games.game WHERE season_id = $1")
        .bind(id)
        .fetch_one(&mut *db)
        .await?;
    sqlx::query("DELETE FROM games.season WHERE id = $1")
        .bind(id)
        .execute(db)
        .await?;
    Ok(Some(Removed { id, name, games }))
}
