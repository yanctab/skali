//! The queries of the `calendar` module. Its tables are in the schema
//! `calendar`.

use chrono::{DateTime, Utc};
use chrono_tz::Tz;
use skali_module_api::serde::Serialize;
use skali_module_api::serde_json;
use skali_module_api::sqlx::{
    self, postgres::PgRow, types::Json, PgConnection, PgExecutor, PgPool, Row,
};
use skali_module_api::UserId;

use crate::saved::SavedFilter;
use crate::source::{Event, GameMark, Kind, Skipped, Source, SourceRecord, Status};
use crate::svenskalag::two_sides;
use crate::sync::{By, Counts, Outcome, Run};
use crate::why::Why;

const SOURCE_COLUMNS: &str = "id, name, kind, settings, sync_daily,
    (SELECT count(*) FROM calendar.event e WHERE e.source_id = source.id) AS events";

fn source_record(row: PgRow) -> Result<SourceRecord, sqlx::Error> {
    let Json(mut source): Json<serde_json::Value> = row.try_get("settings")?;
    source["kind"] = row.try_get::<String, _>("kind")?.into();
    Ok(SourceRecord {
        id: row.try_get("id")?,
        name: row.try_get("name")?,
        sync_daily: row.try_get("sync_daily")?,
        // Not serde's own message, which repeats the value it could not read
        source: serde_json::from_value(source)
            .map_err(|_| sqlx::Error::Decode("unreadable source settings".into()))?,
        events: row.try_get("events")?,
    })
}

/// The settings of a source without its kind, which has a column of its own.
fn settings(source: &Source) -> Result<Json<serde_json::Value>, sqlx::Error> {
    let mut settings =
        serde_json::to_value(source).map_err(|error| sqlx::Error::Encode(error.into()))?;
    if let Some(settings) = settings.as_object_mut() {
        settings.remove("kind");
    }
    Ok(Json(settings))
}

/// Every source, by name.
pub async fn sources(db: &PgPool) -> Result<Vec<SourceRecord>, sqlx::Error> {
    let query = format!("SELECT {SOURCE_COLUMNS} FROM calendar.source ORDER BY name, id");
    let rows = sqlx::query(&query).fetch_all(db).await?;
    rows.into_iter().map(source_record).collect()
}

pub async fn insert_source(
    db: &PgPool,
    name: &str,
    source: &Source,
    sync_daily: bool,
) -> Result<SourceRecord, sqlx::Error> {
    let query = format!(
        "INSERT INTO calendar.source (name, kind, settings, sync_daily) VALUES ($1, $2, $3, $4)
         RETURNING {SOURCE_COLUMNS}"
    );
    let row = sqlx::query(&query)
        .bind(name)
        .bind(source.kind())
        .bind(settings(source)?)
        .bind(sync_daily)
        .fetch_one(db)
        .await?;
    source_record(row)
}

/// Replaces what is stored of a source; none when there is none with that id.
pub async fn update_source(
    db: &PgPool,
    id: i64,
    name: &str,
    source: &Source,
    sync_daily: bool,
) -> Result<Option<SourceRecord>, sqlx::Error> {
    let query = format!(
        "UPDATE calendar.source
         SET name = $2, kind = $3, settings = $4, sync_daily = $5, updated_at = now()
         WHERE id = $1
         RETURNING {SOURCE_COLUMNS}"
    );
    let row = sqlx::query(&query)
        .bind(id)
        .bind(name)
        .bind(source.kind())
        .bind(settings(source)?)
        .bind(sync_daily)
        .fetch_optional(db)
        .await?;
    row.map(source_record).transpose()
}

/// Deletes a source, with its events and runs, and gives it as it was. None
/// when there is no source with that id.
///
/// The caller holds the source's sync lock, so that no sync adds an event
/// between the count and the deletion.
pub async fn delete_source(
    db: &mut PgConnection,
    id: i64,
) -> Result<Option<SourceRecord>, sqlx::Error> {
    let query = format!("SELECT {SOURCE_COLUMNS} FROM calendar.source WHERE id = $1");
    let row = sqlx::query(&query)
        .bind(id)
        .fetch_optional(&mut *db)
        .await?;
    let Some(record) = row.map(source_record).transpose()? else {
        return Ok(None);
    };
    sqlx::query("DELETE FROM calendar.source WHERE id = $1")
        .bind(id)
        .execute(db)
        .await?;
    Ok(Some(record))
}

/// Whether there is a source with that id.
pub async fn source_exists(db: &mut PgConnection, id: i64) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM calendar.source WHERE id = $1)")
        .bind(id)
        .fetch_one(db)
        .await
}

/// An imported event as it is stored: what the source said, under an id of
/// our own.
#[derive(Debug, Clone, Serialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Stored {
    pub id: i64,
    #[serde(flatten)]
    pub event: Event,
}

/// The imported events of a source, the earliest first, their times told in
/// `timezone`. Manual events are of no source, and never among them.
pub async fn imported_events(
    db: impl PgExecutor<'_>,
    source_id: i64,
    timezone: Tz,
) -> Result<Vec<Stored>, sqlx::Error> {
    let rows = sqlx::query(
        "SELECT * FROM calendar.event WHERE source_id = $1 AND origin = 'svenskalag'
         ORDER BY starts_at, id",
    )
    .bind(source_id)
    .fetch_all(db)
    .await?;
    rows.into_iter()
        .map(|row| {
            let time = |column| {
                row.try_get::<DateTime<Utc>, _>(column)
                    .map(|time| time.with_timezone(&timezone))
            };
            let event = Event {
                source_ref: row.try_get("source_ref")?,
                kind: match row.try_get::<&str, _>("kind")? {
                    "match" => Kind::Match,
                    "cup" => Kind::Cup,
                    "practice" => Kind::Practice,
                    _ => Kind::Event,
                },
                status: match row.try_get::<&str, _>("status")? {
                    "cancelled" => Status::Cancelled,
                    _ => Status::Scheduled,
                },
                team: row.try_get("team")?,
                title: row.try_get("title")?,
                home: row.try_get("home")?,
                away: row.try_get("away")?,
                series: row.try_get("series")?,
                game_mark: match row.try_get::<Option<&str>, _>("game_mark")? {
                    Some("maybe") => Some(GameMark::Maybe),
                    Some("game") => Some(GameMark::Game),
                    Some("not_game") => Some(GameMark::NotGame),
                    _ => None,
                },
                starts_at: time("starts_at")?,
                ends_at: time("ends_at")?,
                all_day: row.try_get("all_day")?,
                gathers_at: time("gathers_at")?,
                venue: row.try_get("venue")?,
                description: row.try_get("description")?,
            };
            Ok(Stored {
                id: row.try_get("id")?,
                event,
            })
        })
        .collect()
}

/// Keeps others from changing a source's events until the transaction ends.
pub async fn lock_events(db: &mut PgConnection, source_id: i64) -> Result<(), sqlx::Error> {
    sqlx::query("SELECT id FROM calendar.event WHERE source_id = $1 FOR UPDATE")
        .bind(source_id)
        .execute(db)
        .await?;
    Ok(())
}

/// Stores an event the source did not have.
pub async fn insert_event(
    db: &mut PgConnection,
    source_id: i64,
    origin: &str,
    event: &Event,
    now: DateTime<Utc>,
) -> Result<(), sqlx::Error> {
    let query = sqlx::query(
        "INSERT INTO calendar.event (kind, status, team, title, home, away, series, starts_at,
             ends_at, all_day, gathers_at, venue, description, source_ref, synced_at, game_mark,
             origin, source_id)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18)",
    );
    write_event(query, event, now)
        .bind(origin)
        .bind(source_id)
        .execute(db)
        .await?;
    Ok(())
}

/// Stores an event added by hand, and gives its id.
pub async fn insert_manual_event(
    db: &PgPool,
    event: &Event,
    created_by: Option<UserId>,
) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar(
        "INSERT INTO calendar.event (kind, status, team, title, starts_at, ends_at, all_day,
             gathers_at, venue, description, created_by, home, away, series, origin)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, 'manual')
         RETURNING id",
    )
    .bind(event.kind.as_str())
    .bind(event.status.as_str())
    .bind(&event.team)
    .bind(&event.title)
    .bind(event.starts_at.to_utc())
    .bind(event.ends_at.to_utc())
    .bind(event.all_day)
    .bind(event.gathers_at.to_utc())
    .bind(&event.venue)
    .bind(&event.description)
    .bind(created_by)
    .bind(&event.home)
    .bind(&event.away)
    .bind(&event.series)
    .fetch_one(db)
    .await
}

/// Replaces what is stored of the manual event with that id; false when there
/// is none.
pub async fn update_manual_event(db: &PgPool, id: i64, event: &Event) -> Result<bool, sqlx::Error> {
    let done = sqlx::query(
        "UPDATE calendar.event SET kind = $2, team = $3, title = $4, starts_at = $5,
             ends_at = $6, gathers_at = $7, venue = $8, description = $9, home = $10,
             away = $11, series = $12, updated_at = now()
         WHERE id = $1 AND origin = 'manual'",
    )
    .bind(id)
    .bind(event.kind.as_str())
    .bind(&event.team)
    .bind(&event.title)
    .bind(event.starts_at.to_utc())
    .bind(event.ends_at.to_utc())
    .bind(event.gathers_at.to_utc())
    .bind(&event.venue)
    .bind(&event.description)
    .bind(&event.home)
    .bind(&event.away)
    .bind(&event.series)
    .execute(db)
    .await?;
    Ok(done.rows_affected() > 0)
}

/// Deletes the manual event with that id; false when there is none.
pub async fn delete_manual_event(db: &PgPool, id: i64) -> Result<bool, sqlx::Error> {
    let done = sqlx::query("DELETE FROM calendar.event WHERE id = $1 AND origin = 'manual'")
        .bind(id)
        .execute(db)
        .await?;
    Ok(done.rows_affected() > 0)
}

/// Marks the tagged event with that id; false when there is none. A game is a
/// cup with no series, between the two sides that are stored of it.
pub async fn mark_game(db: &PgPool, id: i64, game: bool) -> Result<bool, sqlx::Error> {
    let done = sqlx::query(
        "UPDATE calendar.event SET
             kind = CASE WHEN $2 THEN 'cup' ELSE 'event' END,
             home = CASE WHEN $2 THEN home END,
             away = CASE WHEN $2 THEN away END,
             series = NULL,
             game_mark = CASE WHEN $2 THEN 'game' ELSE 'not_game' END,
             updated_at = now()
         WHERE id = $1 AND game_mark = 'maybe'",
    )
    .bind(id)
    .bind(game)
    .execute(db)
    .await?;
    Ok(done.rows_affected() > 0)
}

/// Takes back the mark of the event with that id, which is then tagged again
/// with the two sides of its title; false when it has no mark.
pub async fn unmark_game(db: &PgPool, id: i64) -> Result<bool, sqlx::Error> {
    let title: Option<String> = sqlx::query_scalar(
        "SELECT title FROM calendar.event WHERE id = $1 AND game_mark IN ('game', 'not_game')",
    )
    .bind(id)
    .fetch_optional(db)
    .await?;
    let Some((home, away)) = title.as_deref().and_then(two_sides) else {
        return Ok(false);
    };
    // Not of a title that a sync has changed since it was read
    let done = sqlx::query(
        "UPDATE calendar.event SET
             kind = 'event', home = $3, away = $4, series = NULL, game_mark = 'maybe',
             updated_at = now()
         WHERE id = $1 AND title = $2 AND game_mark IN ('game', 'not_game')",
    )
    .bind(id)
    .bind(&title)
    .bind(home)
    .bind(away)
    .execute(db)
    .await?;
    Ok(done.rows_affected() > 0)
}

/// Replaces what is stored of the event with that id.
pub async fn update_event(
    db: &mut PgConnection,
    id: i64,
    event: &Event,
    now: DateTime<Utc>,
) -> Result<(), sqlx::Error> {
    let query = sqlx::query(
        "UPDATE calendar.event SET kind = $1, status = $2, team = $3, title = $4, home = $5,
             away = $6, series = $7, starts_at = $8, ends_at = $9, all_day = $10,
             gathers_at = $11, venue = $12, description = $13, source_ref = $14,
             synced_at = $15, game_mark = $16, updated_at = now()
         WHERE id = $17",
    );
    write_event(query, event, now).bind(id).execute(db).await?;
    Ok(())
}

/// Says that the events with these ids are as the feed has them.
pub async fn touch_events(
    db: &mut PgConnection,
    ids: &[i64],
    now: DateTime<Utc>,
) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE calendar.event SET synced_at = $2 WHERE id = ANY($1)")
        .bind(ids)
        .bind(now)
        .execute(db)
        .await?;
    Ok(())
}

type Query<'q> = sqlx::query::Query<'q, sqlx::Postgres, sqlx::postgres::PgArguments>;

/// The values of an event, as `$1` to `$16`.
fn write_event<'q>(query: Query<'q>, event: &'q Event, now: DateTime<Utc>) -> Query<'q> {
    query
        .bind(event.kind.as_str())
        .bind(event.status.as_str())
        .bind(&event.team)
        .bind(&event.title)
        .bind(&event.home)
        .bind(&event.away)
        .bind(&event.series)
        .bind(event.starts_at.to_utc())
        .bind(event.ends_at.to_utc())
        .bind(event.all_day)
        .bind(event.gathers_at.to_utc())
        .bind(&event.venue)
        .bind(&event.description)
        .bind(&event.source_ref)
        .bind(now)
        .bind(event.game_mark.map(GameMark::as_str))
}

pub async fn delete_events(db: &mut PgConnection, ids: &[i64]) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM calendar.event WHERE id = ANY($1)")
        .bind(ids)
        .execute(db)
        .await?;
    Ok(())
}

/// Writes a run to the log and returns it as stored.
pub async fn insert_run(
    db: impl PgExecutor<'_>,
    source_id: i64,
    by: By,
    (started_at, finished_at): (DateTime<Utc>, DateTime<Utc>),
    (result, counts, skipped, why): (Outcome, Counts, &[Skipped], Option<Why>),
) -> Result<Run, sqlx::Error> {
    let row = sqlx::query(
        "INSERT INTO calendar.run (source_id, trigger, actor_user_id, started_at, finished_at,
             result, added, updated, cancelled, deleted, error, skipped, why)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13)
         RETURNING *",
    )
    .bind(source_id)
    .bind(by.trigger.as_str())
    .bind(by.actor)
    .bind(started_at)
    .bind(finished_at)
    .bind(result.as_str())
    .bind(counts.added)
    .bind(counts.updated)
    .bind(counts.cancelled)
    .bind(counts.deleted)
    .bind(why.map(|why| why.to_string()))
    .bind(Json(skipped))
    .bind(why.map(Json))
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
        why: row
            .try_get::<Option<Json<Why>>, _>("why")?
            .map(|Json(why)| why),
        skipped: row.try_get::<Json<Vec<Skipped>>, _>("skipped")?.0,
    })
}

/// Takes the lock on syncing a source until the transaction ends; false when
/// another has it.
pub async fn lock_sync(db: &mut PgConnection, source_id: i64) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar("SELECT pg_try_advisory_xact_lock(hashtextextended('calendar.sync', $1))")
        .bind(source_id)
        .fetch_one(db)
        .await
}

/// The runs of a source, the latest first: all of them when `latest` is none.
pub async fn runs(
    db: &PgPool,
    source_id: i64,
    latest: Option<i64>,
) -> Result<Vec<Run>, sqlx::Error> {
    let query = "SELECT * FROM calendar.run WHERE source_id = $1 ORDER BY id DESC LIMIT $2";
    let rows = sqlx::query(query)
        .bind(source_id)
        .bind(latest)
        .fetch_all(db)
        .await?;
    rows.into_iter().map(run).collect()
}

pub async fn saved_filter(
    db: &PgPool,
    user_id: UserId,
    tile_id: &str,
) -> Result<Option<SavedFilter>, sqlx::Error> {
    let row =
        sqlx::query("SELECT filter FROM calendar.saved_filter WHERE user_id = $1 AND tile_id = $2")
            .bind(user_id)
            .bind(tile_id)
            .fetch_optional(db)
            .await?;
    row.map(|row| {
        row.try_get::<Json<SavedFilter>, _>("filter")
            .map(|json| json.0)
    })
    .transpose()
}

pub async fn save_filter(
    db: &PgPool,
    user_id: UserId,
    tile_id: &str,
    filter: &SavedFilter,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO calendar.saved_filter (user_id, tile_id, filter) VALUES ($1, $2, $3)
         ON CONFLICT (user_id, tile_id) DO UPDATE SET filter = $3, updated_at = now()",
    )
    .bind(user_id)
    .bind(tile_id)
    .bind(Json(filter))
    .execute(db)
    .await?;
    Ok(())
}

/// Removes every saved filter of the user.
pub async fn delete_filters(db: &mut PgConnection, user_id: UserId) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM calendar.saved_filter WHERE user_id = $1")
        .bind(user_id)
        .execute(db)
        .await?;
    Ok(())
}

pub async fn delete_filter(db: &PgPool, user_id: UserId, tile_id: &str) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM calendar.saved_filter WHERE user_id = $1 AND tile_id = $2")
        .bind(user_id)
        .bind(tile_id)
        .execute(db)
        .await?;
    Ok(())
}

/// The pairs chosen by hand: the calendar's team and the id in `teams`, none
/// for "No team".
pub async fn team_pairs(db: &PgPool) -> Result<Vec<(String, Option<i64>)>, sqlx::Error> {
    sqlx::query_as("SELECT team, team_id FROM calendar.team_pair")
        .fetch_all(db)
        .await
}

/// What an admin chose for a calendar team.
#[derive(Debug, Clone, Copy)]
pub enum PairChoice {
    /// This team of `teams`.
    Team(i64),
    /// No team: unpaired, whatever its name.
    NoTeam,
    /// Paired by its name again: the choice is forgotten.
    ByName,
}

/// Stores the choice for a calendar team, or forgets it.
pub async fn save_team_pair(
    db: &PgPool,
    team: &str,
    choice: PairChoice,
) -> Result<(), sqlx::Error> {
    let upsert = "INSERT INTO calendar.team_pair (team, team_id) VALUES ($1, $2)
                  ON CONFLICT (team) DO UPDATE SET team_id = EXCLUDED.team_id";
    let query = match choice {
        PairChoice::Team(id) => sqlx::query(upsert).bind(team).bind(Some(id)),
        PairChoice::NoTeam => sqlx::query(upsert).bind(team).bind(None::<i64>),
        PairChoice::ByName => {
            sqlx::query("DELETE FROM calendar.team_pair WHERE team = $1").bind(team)
        }
    };
    query.execute(db).await.map(|_| ())
}

/// Gives each team that has an event and no colour the next one: the lowest of
/// the sixteen that no team has, and after them the least used. In a
/// transaction of the caller's: two cannot give colours at once.
pub async fn colour_new_teams(db: &mut PgConnection) -> Result<(), sqlx::Error> {
    // Most writes bring no new team, and take no lock
    if uncoloured_teams(db).await?.is_empty() {
        return Ok(());
    }
    // Readers go on; the next writer waits, and then sees what was given here
    sqlx::query("LOCK TABLE calendar.team_colour IN SHARE ROW EXCLUSIVE MODE")
        .execute(&mut *db)
        .await?;
    for team in uncoloured_teams(db).await? {
        sqlx::query(
            "INSERT INTO calendar.team_colour (team, colour)
             SELECT $1, colour FROM generate_series(1, 16) AS colour
             LEFT JOIN calendar.team_colour AS given USING (colour)
             GROUP BY colour ORDER BY count(given.team), colour LIMIT 1",
        )
        .bind(team)
        .execute(&mut *db)
        .await?;
    }
    Ok(())
}

async fn uncoloured_teams(db: &mut PgConnection) -> Result<Vec<String>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT DISTINCT team FROM calendar.event AS event
         WHERE team <> '' AND NOT EXISTS
             (SELECT FROM calendar.team_colour AS given WHERE given.team = event.team)
         ORDER BY team",
    )
    .fetch_all(db)
    .await
}

/// Each team's colour.
pub async fn team_colours(db: &PgPool) -> Result<Vec<(String, i16)>, sqlx::Error> {
    sqlx::query_as("SELECT team, colour FROM calendar.team_colour")
        .fetch_all(db)
        .await
}

pub async fn save_team_colour(db: &PgPool, team: &str, colour: i16) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO calendar.team_colour (team, colour) VALUES ($1, $2)
         ON CONFLICT (team) DO UPDATE SET colour = EXCLUDED.colour",
    )
    .bind(team)
    .bind(colour)
    .execute(db)
    .await?;
    Ok(())
}
