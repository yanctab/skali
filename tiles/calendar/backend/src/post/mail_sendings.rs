//! The record of the weekend post's sendings, the weekly ones and those sent
//! at once.

use chrono::{DateTime, NaiveDate, NaiveDateTime, Utc};
use skali_module_api::serde::Serialize;
use skali_module_api::sqlx::{self, PgConnection, PgExecutor, PgPool};
use skali_module_api::UserId;

use super::names::Language;
use super::render::{named, Game};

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
/// sending that failed, for all or some, or was held, is claimed again. Another tick that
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
             WHERE old.result IN ('failed', 'partly_failed', 'held')
         RETURNING reached, unreached",
    )
    .bind(saturday)
    .fetch_optional(db)
    .await?;
    Ok(claimed.map(|(reached, unreached)| Before { reached, unreached }))
}

/// Records that the weekend's mail is held, as its picture cannot be made.
pub async fn hold(
    db: &mut PgConnection,
    saturday: NaiveDate,
    reason: &str,
    game: Option<&Game>,
    side: Option<&str>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE calendar.post_sending
         SET result = 'held', reason = $2, held_game = $3, held_side = $4, held_game_at = $5,\n             at = now()
         WHERE scheduled AND saturday = $1",
    )
    .bind(saturday)
    .bind(reason)
    .bind(game.map(|game| &game.teams))
    .bind(side)
    .bind(game.map(|game| game.at))
    .execute(db)
    .await?;
    Ok(())
}

/// A weekend that is held: why, and for a name too wide in which game and on
/// which side.
#[derive(Serialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Held {
    pub saturday: NaiveDate,
    pub reason: String,
    pub game: Option<String>,
    pub side: Option<String>,
}

/// The held weekend that has not started by `today`, if there is one: the
/// nearest, as nothing is sent for one that has. Its game is named in `language`.
pub async fn held(
    db: &PgPool,
    today: NaiveDate,
    language: Language,
) -> Result<Option<Held>, sqlx::Error> {
    type Row = (
        NaiveDate,
        String,
        Option<String>,
        Option<String>,
        Option<NaiveDateTime>,
    );
    let row: Option<Row> = sqlx::query_as(
        "SELECT saturday, reason, held_game, held_side, held_game_at FROM calendar.post_sending
         WHERE scheduled AND result = 'held' AND saturday > $1
         ORDER BY saturday LIMIT 1",
    )
    .bind(today)
    .fetch_optional(db)
    .await?;
    Ok(row.map(|(saturday, reason, teams, side, at)| Held {
        saturday,
        reason,
        // One held before the time was stored keeps the name it has
        game: match (teams, at) {
            (Some(teams), Some(at)) => Some(named(at, &teams, language)),
            (teams, _) => teams,
        },
        side,
    }))
}

/// Takes on the telling that the weekend is held; whether it was still to be
/// done. Two ticks at once cannot both take it.
pub async fn take_telling(db: &PgPool, saturday: NaiveDate) -> Result<bool, sqlx::Error> {
    let taken = sqlx::query(
        "UPDATE calendar.post_sending SET held_told = true
         WHERE scheduled AND saturday = $1 AND result = 'held' AND NOT held_told",
    )
    .bind(saturday)
    .execute(db)
    .await?;
    Ok(taken.rows_affected() > 0)
}

/// Leaves the telling to a later tick, as the mail did not go out.
pub async fn untold(db: &PgPool, saturday: NaiveDate) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE calendar.post_sending SET held_told = false
         WHERE scheduled AND saturday = $1",
    )
    .bind(saturday)
    .execute(db)
    .await?;
    Ok(())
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
             WHERE old.result IN ('failed', 'no_games', 'no_recipients', 'held')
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
