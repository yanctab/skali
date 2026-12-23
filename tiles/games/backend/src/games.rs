//! The stored games.

use chrono::{DateTime, NaiveDate, Utc};
use chrono_tz::Tz;
use skali_module_api::serde::Serialize;
use skali_module_api::sqlx::{self, postgres::PgRow, PgExecutor, Row};

use crate::source::{default_timezone, Game, Kind, Status};

/// A game as it is stored: what the source said, under an id of our own.
#[derive(Debug, Clone, Serialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Stored {
    pub id: i64,
    #[serde(flatten)]
    pub game: Game,
}

/// Which games to list: those that match everything that is given.
#[derive(Debug, Default)]
pub struct Filter {
    /// The id of a season.
    pub season: Option<i64>,
    pub team: Option<String>,
    /// The first and last day a game may start on, in its season's timezone.
    pub from: Option<NaiveDate>,
    pub to: Option<NaiveDate>,
    pub status: Option<Status>,
}

/// The stored games, the earliest first, their times in the timezone of
/// their season's source.
pub async fn list_games(
    db: impl PgExecutor<'_>,
    filter: &Filter,
) -> Result<Vec<Stored>, sqlx::Error> {
    let rows = sqlx::query(
        "WITH listed AS (
             SELECT g.*, coalesce(s.source_settings->>'timezone', $6) AS timezone
             FROM games.game g JOIN games.season s ON s.id = g.season_id
         )
         SELECT * FROM listed
         WHERE ($1::bigint IS NULL OR season_id = $1)
           AND ($2::text IS NULL OR team = $2)
           AND ($3::date IS NULL OR (starts_at AT TIME ZONE timezone)::date >= $3)
           AND ($4::date IS NULL OR (starts_at AT TIME ZONE timezone)::date <= $4)
           AND ($5::text IS NULL OR status = $5)
         ORDER BY starts_at, team, id",
    )
    .bind(filter.season)
    .bind(&filter.team)
    .bind(filter.from)
    .bind(filter.to)
    .bind(filter.status.map(Status::as_str))
    .bind(default_timezone())
    .fetch_all(db)
    .await?;
    rows.into_iter().map(stored).collect()
}

fn stored(row: PgRow) -> Result<Stored, sqlx::Error> {
    let timezone: Tz = row
        .try_get::<&str, _>("timezone")?
        .parse()
        .map_err(|_| sqlx::Error::Decode("unknown timezone".into()))?;
    let time = |column| {
        let time: Result<DateTime<Utc>, _> = row.try_get(column);
        time.map(|time| time.with_timezone(&timezone))
    };
    Ok(Stored {
        id: row.try_get("id")?,
        game: Game {
            source_ref: row.try_get("source_ref")?,
            kind: match row.try_get::<&str, _>("kind")? {
                "cup" => Kind::Cup,
                _ => Kind::Match,
            },
            status: match row.try_get::<&str, _>("status")? {
                "cancelled" => Status::Cancelled,
                _ => Status::Scheduled,
            },
            team: row.try_get("team")?,
            home: row.try_get("home")?,
            away: row.try_get("away")?,
            series: row.try_get("series")?,
            title: row.try_get("title")?,
            starts_at: time("starts_at")?,
            ends_at: time("ends_at")?,
            all_day: row.try_get("all_day")?,
            gathers_at: time("gathers_at")?,
            venue: row.try_get("venue")?,
        },
    })
}
