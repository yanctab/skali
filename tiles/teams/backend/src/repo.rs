//! The queries of the `teams` module. Its tables are in the schema `teams`.

use skali_module_api::sqlx::{self, PgPool, Row};

use crate::list::Listed;
use crate::source::Source;

/// The source, if one is saved.
pub async fn load(db: &PgPool) -> Result<Option<Source>, sqlx::Error> {
    let Some(row) = sqlx::query("SELECT * FROM teams.source")
        .fetch_optional(db)
        .await?
    else {
        return Ok(None);
    };
    Ok(Some(Source {
        address: row.try_get("address")?,
        coach_headings: row.try_get("coach_headings")?,
        other_headings: row.try_get("other_headings")?,
        pause_ms: u32::try_from(row.try_get::<i64, _>("pause_ms")?)
            .map_err(|error| sqlx::Error::Decode(Box::new(error)))?,
    }))
}

/// Saves the source, or replaces the one there was.
pub async fn save(db: &PgPool, source: &Source) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO teams.source (kind, address, coach_headings, other_headings, pause_ms)
         VALUES ('svenskalag', $1, $2, $3, $4)
         ON CONFLICT (only_one) DO UPDATE SET
             (address, coach_headings, other_headings, pause_ms, updated_at) =
             (EXCLUDED.address, EXCLUDED.coach_headings, EXCLUDED.other_headings,
              EXCLUDED.pause_ms, now())",
    )
    .bind(&source.address)
    .bind(&source.coach_headings)
    .bind(&source.other_headings)
    .bind(i64::from(source.pause_ms))
    .execute(db)
    .await?;
    Ok(())
}

/// Stores the teams of the list, in its order.
pub async fn store(db: &PgPool, teams: &[Listed]) -> Result<(), sqlx::Error> {
    let mut transaction = db.begin().await?;
    for (position, team) in (0_i32..).zip(teams) {
        sqlx::query(
            "INSERT INTO teams.team (name, origin, source_ref, group_heading, position)
             VALUES ($1, 'svenskalag', $2, $3, $4)",
        )
        .bind(&team.name)
        .bind(&team.path)
        .bind(&team.group)
        .bind(position)
        .execute(&mut *transaction)
        .await?;
    }
    transaction.commit().await
}
