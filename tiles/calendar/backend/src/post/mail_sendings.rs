//! The record of the weekend post's sendings, the weekly ones and those sent
//! at once.

use chrono::{DateTime, NaiveDate, Utc};
use skali_module_api::serde::Serialize;
use skali_module_api::sqlx::{self, PgConnection, PgExecutor, PgPool};
use skali_module_api::UserId;

/// As many as the tab lists.
const LAST: i64 = 5;

#[derive(Serialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Sending {
    saturday: NaiveDate,
    result: String,
    reason: Option<String>,
    /// Who sent it by hand; nobody for the weekly mail.
    #[serde(skip)]
    pub sent_by: Option<UserId>,
}

/// The last sendings, the latest weekend first.
///
/// One with no result is under way for an hour after it was claimed, and is
/// not listed. After that it is listed as interrupted: the database failed or
/// the program stopped, and it is not sent again.
pub async fn last(db: &PgPool) -> Result<Vec<Sending>, sqlx::Error> {
    let rows: Vec<(NaiveDate, String, Option<String>, Option<UserId>)> = sqlx::query_as(
        "SELECT saturday, COALESCE(result, 'interrupted'), reason, sent_by
         FROM calendar.post_sending
         WHERE scheduled AND (result IS NOT NULL OR at < now() - interval '1 hour')
         ORDER BY saturday DESC LIMIT $1",
    )
    .bind(LAST)
    .fetch_all(db)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(saturday, result, reason, sent_by)| Sending {
            saturday,
            result,
            reason,
            sent_by,
        })
        .collect())
}

/// Who a claimed weekend has been mailed to before, by recipient id.
#[derive(Default)]
pub struct Before {
    pub reached: Vec<i64>,
    pub unreached: Vec<i64>,
}

/// How a sending went.
#[derive(Clone)]
pub struct Outcome {
    pub result: &'static str,
    /// Why it failed, when it did.
    pub reason: Option<String>,
    /// Everyone the weekend has been mailed to, also by earlier attempts.
    pub reached: Vec<i64>,
    /// Those this attempt could not send to.
    pub unreached: Vec<i64>,
}

/// Records that the weekend is being mailed; `None` when it is not to be. A
/// sending that failed, for all or some, is claimed again. Another tick that
/// claims it waits until this one commits or gives up.
pub async fn claim(
    db: &mut PgConnection,
    saturday: NaiveDate,
) -> Result<Option<Before>, sqlx::Error> {
    let claimed: Option<(Vec<i64>, Vec<i64>)> = sqlx::query_as(
        "INSERT INTO calendar.post_sending AS old (saturday) VALUES ($1)
         ON CONFLICT (saturday) WHERE scheduled DO UPDATE
             SET result = NULL, reason = NULL, at = now(),
                 -- One that reached nobody is the weekly mail's from here
                 sent_by = CASE WHEN old.result = 'partly_failed' THEN old.sent_by END
             WHERE old.result IN ('failed', 'partly_failed')
         RETURNING reached, unreached",
    )
    .bind(saturday)
    .fetch_optional(db)
    .await?;
    Ok(claimed.map(|(reached, unreached)| Before { reached, unreached }))
}

/// What the weekend's row says of its sending.
#[derive(Default)]
pub struct State {
    /// When the post went out, if it has.
    pub sent_at: Option<DateTime<Utc>>,
    /// Whether it is being sent right now.
    pub under_way: bool,
    /// Who sent it by hand; nobody for the weekly mail.
    pub sent_by: Option<UserId>,
    /// How many have got it.
    pub reached: usize,
}

pub async fn state(db: &PgPool, saturday: NaiveDate) -> Result<State, sqlx::Error> {
    type Row = (Option<DateTime<Utc>>, bool, Option<UserId>, Vec<i64>);
    let row: Option<Row> = sqlx::query_as(
        "SELECT CASE WHEN result IN ('sent', 'partly_failed') THEN at END,
                result IS NULL AND at >= now() - interval '1 hour',
                sent_by, reached
         FROM calendar.post_sending WHERE scheduled AND saturday = $1",
    )
    .bind(saturday)
    .fetch_optional(db)
    .await?;
    Ok(
        row.map_or_else(State::default, |(sent_at, under_way, sent_by, reached)| {
            State {
                sent_at,
                under_way,
                sent_by,
                reached: reached.len(),
            }
        }),
    )
}

/// Takes the weekend's row for a sending to everyone that somebody asked for,
/// as [`claim`] does for the tick; `None` when it is not to be sent. A post
/// that has gone out is taken only when `seen` is when it did: a second press
/// of the same button does not know of the first one's sending.
pub async fn claim_again(
    db: &PgPool,
    saturday: NaiveDate,
    seen: Option<DateTime<Utc>>,
    by: Option<UserId>,
) -> Result<Option<Before>, sqlx::Error> {
    let claimed: Option<(Vec<i64>, Vec<i64>)> = sqlx::query_as(
        "INSERT INTO calendar.post_sending AS old (saturday, sent_by) VALUES ($1, $3)
         ON CONFLICT (saturday) WHERE scheduled DO UPDATE
             SET result = NULL, reason = NULL, at = now(), sent_by = $3
             WHERE old.result IN ('failed', 'no_games', 'no_recipients')
                 OR (old.result IS NULL AND old.at < now() - interval '1 hour')
                 OR (old.result IN ('sent', 'partly_failed') AND old.at = $2)
         RETURNING reached, unreached",
    )
    .bind(saturday)
    .bind(seen)
    .bind(by)
    .fetch_optional(db)
    .await?;
    Ok(claimed.map(|(reached, unreached)| Before { reached, unreached }))
}

/// Records how the weekend's sending went.
pub async fn finish<'e>(
    db: impl PgExecutor<'e>,
    saturday: NaiveDate,
    outcome: Outcome,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE calendar.post_sending
         SET result = $2, reason = $3, reached = $4, unreached = $5, at = now()
         WHERE scheduled AND saturday = $1",
    )
    .bind(saturday)
    .bind(outcome.result)
    .bind(outcome.reason)
    .bind(outcome.reached)
    .bind(outcome.unreached)
    .execute(db)
    .await?;
    Ok(())
}

/// Records a sending somebody asked for. It is not the weekend's: it neither
/// stops the weekly one nor is listed with it.
pub async fn record_now(
    db: &PgPool,
    saturday: NaiveDate,
    outcome: &Outcome,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO calendar.post_sending
             (saturday, scheduled, result, reason, reached, unreached)
         VALUES ($1, false, $2, $3, $4, $5)",
    )
    .bind(saturday)
    .bind(outcome.result)
    .bind(&outcome.reason)
    .bind(&outcome.reached)
    .bind(&outcome.unreached)
    .execute(db)
    .await?;
    Ok(())
}
