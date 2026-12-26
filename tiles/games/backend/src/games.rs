//! The stored games.

use chrono::{DateTime, Utc};
use chrono_tz::Tz;
use skali_module_api::serde::Serialize;
use skali_module_api::sqlx::{self, postgres::PgRow, PgExecutor, Row};

use crate::source::{default_timezone, Game, Kind, Status};

/// A game as it is stored: what the source said, under an id of our own.
#[derive(Debug, Clone, Serialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Stored {
    pub id: i64,
    pub season_id: i64,
    #[serde(flatten)]
    pub game: Game,
}

/// The stored games, those of one season or of all, the earliest first, their
/// times in the timezone of their season's source.
pub async fn list_games(
    db: impl PgExecutor<'_>,
    season: Option<i64>,
) -> Result<Vec<Stored>, sqlx::Error> {
    let rows = sqlx::query(
        "SELECT g.*, coalesce(s.source_settings->>'timezone', $2) AS timezone
         FROM games.game g JOIN games.season s ON s.id = g.season_id
         WHERE $1::bigint IS NULL OR g.season_id = $1
         ORDER BY g.starts_at, g.team, g.id",
    )
    .bind(season)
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
        season_id: row.try_get("season_id")?,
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
