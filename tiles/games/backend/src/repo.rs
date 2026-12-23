//! The queries of the `games` module. Its tables are in the schema `games`.

use chrono::NaiveDate;
use skali_module_api::serde_json;
use skali_module_api::sqlx::{self, postgres::PgRow, types::Json, PgConnection, PgPool, Row};

use crate::season::{Half, Season, SyncDate};
use crate::source::Source;

const COLUMNS: &str = "id, name, half, year, starts_on, ends_on, source_kind, source_settings,
    (SELECT coalesce(jsonb_agg(to_jsonb(p) - 'season_id' ORDER BY p.date), '[]')
       FROM games.planned_sync p WHERE p.season_id = season.id) AS sync_dates";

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
    let query = format!(
        "INSERT INTO games.season (name, half, year, starts_on, ends_on)
         VALUES ($1, $2, $3, $4, $5)
         RETURNING id"
    );
    let mut transaction = db.begin().await?;
    let id: i64 = sqlx::query_scalar(&query)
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
