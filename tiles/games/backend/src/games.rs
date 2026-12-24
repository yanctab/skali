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
    pub season_id: i64,
    #[serde(flatten)]
    pub game: Game,
}

/// A game as the read API answers it. Other tiles rely on these fields, so
/// nothing of the source or the sync is among them.
#[derive(Debug, Serialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Listed {
    pub id: i64,
    pub season_id: i64,
    pub kind: Kind,
    pub status: Status,
    pub team: String,
    pub home: Option<String>,
    pub away: Option<String>,
    pub series: Option<String>,
    pub title: String,
    pub starts_at: DateTime<Tz>,
    /// For an all-day game, the midnight after its last day.
    pub ends_at: DateTime<Tz>,
    pub all_day: bool,
    pub gathers_at: DateTime<Tz>,
    pub venue: String,
}

impl From<Stored> for Listed {
    fn from(
        Stored {
            id,
            season_id,
            game,
        }: Stored,
    ) -> Listed {
        Listed {
            id,
            season_id,
            kind: game.kind,
            status: game.status,
            team: game.team,
            home: game.home,
            away: game.away,
            series: game.series,
            title: game.title,
            starts_at: game.starts_at,
            ends_at: game.ends_at,
            all_day: game.all_day,
            gathers_at: game.gathers_at,
            venue: game.venue,
        }
    }
}

/// Which games to list: those that match everything that is given.
#[derive(Debug, Default)]
pub struct Filter {
    /// The id of a season.
    pub season: Option<i64>,
    /// The name of a team, ignoring case.
    pub team: Option<String>,
    /// The first and last day of the period, both included, in the timezone
    /// of each game's season. A game is on every day from its start to its
    /// end, and is listed when one of them is in the period.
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
           AND ($2::text IS NULL OR lower(team) = lower($2))
           -- The last day: an end at midnight belongs to the day before
           AND ($3::date IS NULL OR (greatest(starts_at, ends_at - interval '1 microsecond')
                   AT TIME ZONE timezone)::date >= $3)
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

/// The teams with games in the season, each once, sorted.
pub async fn teams(db: impl PgExecutor<'_>, season: i64) -> Result<Vec<String>, sqlx::Error> {
    sqlx::query_scalar("SELECT DISTINCT team FROM games.game WHERE season_id = $1 ORDER BY team")
        .bind(season)
        .fetch_all(db)
        .await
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
