//! The queries of the `games` module. Its tables are in the schema `games`.

use chrono::NaiveDate;
use skali_module_api::serde_json;
use skali_module_api::sqlx::{self, postgres::PgRow, types::Json, PgPool, Row};

use crate::season::{Half, Season};
use crate::source::Source;

const COLUMNS: &str = "id, name, half, year, starts_on, ends_on, source_kind, source_settings";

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

/// Adds a season and returns it as stored.
pub async fn insert(
    db: &PgPool,
    name: &str,
    half: Half,
    year: i32,
    (starts_on, ends_on): (NaiveDate, NaiveDate),
) -> Result<Season, sqlx::Error> {
    let query = format!(
        "INSERT INTO games.season (name, half, year, starts_on, ends_on)
         VALUES ($1, $2, $3, $4, $5)
         RETURNING {COLUMNS}"
    );
    let row = sqlx::query(&query)
        .bind(name)
        .bind(half.as_str())
        .bind(year)
        .bind(starts_on)
        .bind(ends_on)
        .fetch_one(db)
        .await?;
    season(row)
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
