//! The record of the weekend post's scheduled sendings.

use chrono::NaiveDate;
use skali_module_api::serde::Serialize;
use skali_module_api::sqlx::{self, PgConnection, PgExecutor, PgPool};

/// As many as the tab lists.
const LAST: i64 = 5;

#[derive(Serialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Sending {
    saturday: NaiveDate,
    result: String,
    reason: Option<String>,
}

/// The last sendings, the latest weekend first.
pub async fn last(db: &PgPool) -> Result<Vec<Sending>, sqlx::Error> {
    let rows: Vec<(NaiveDate, String, Option<String>)> = sqlx::query_as(
        "SELECT saturday, result, reason FROM calendar.post_sending
         WHERE scheduled AND result IS NOT NULL
         ORDER BY saturday DESC LIMIT $1",
    )
    .bind(LAST)
    .fetch_all(db)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(saturday, result, reason)| Sending {
            saturday,
            result,
            reason,
        })
        .collect())
}

/// Records that the weekend is being mailed; false when it is not to be. A
/// failed sending is claimed again. Another tick that claims it waits until
/// this one commits or gives up.
pub async fn claim(db: &mut PgConnection, saturday: NaiveDate) -> Result<bool, sqlx::Error> {
    let claimed = sqlx::query(
        "INSERT INTO calendar.post_sending AS old (saturday) VALUES ($1)
         ON CONFLICT (saturday) WHERE scheduled DO UPDATE
             SET result = NULL, reason = NULL, at = now()
             WHERE old.result = 'failed'",
    )
    .bind(saturday)
    .execute(db)
    .await?;
    Ok(claimed.rows_affected() > 0)
}

/// Records how the weekend's sending went, and why when it failed.
pub async fn finish<'e>(
    db: impl PgExecutor<'e>,
    saturday: NaiveDate,
    result: &str,
    reason: Option<String>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE calendar.post_sending SET result = $2, reason = $3, at = now()
         WHERE scheduled AND saturday = $1",
    )
    .bind(saturday)
    .bind(result)
    .bind(reason)
    .execute(db)
    .await?;
    Ok(())
}
