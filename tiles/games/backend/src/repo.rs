//! The queries of the `games` module. Its tables are in the schema `games`.

use chrono::NaiveDate;
use skali_module_api::sqlx::{self, postgres::PgRow, PgPool, Row};

use crate::season::{Half, Season};

const COLUMNS: &str = "id, name, half, year, starts_on, ends_on";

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
    })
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
