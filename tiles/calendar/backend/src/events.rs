//! The stored events, as a reader of the calendar gets them.

use chrono::{DateTime, Utc};
use chrono_tz::Tz;
use skali_module_api::serde::Serialize;
use skali_module_api::sqlx::{self, postgres::PgRow, PgExecutor, Row};

use crate::source::{Kind, Status};
use crate::zone;

/// An event as the read API and the MCP tools answer it: nothing of its
/// source, and not the description, which is free text of many people.
#[derive(Debug, Serialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Listed {
    pub id: i64,
    /// `svenskalag` or `manual`.
    pub origin: String,
    pub kind: Kind,
    pub status: Status,
    /// Empty for a club event.
    pub team: String,
    pub home: Option<String>,
    pub away: Option<String>,
    pub series: Option<String>,
    pub title: String,
    /// Times are told in the club's timezone.
    pub starts_at: DateTime<Tz>,
    /// For an all-day event, the midnight after its last day.
    pub ends_at: DateTime<Tz>,
    pub all_day: bool,
    pub gathers_at: DateTime<Tz>,
    pub venue: String,
}

/// The stored events, the earliest first.
pub async fn list(db: impl PgExecutor<'_>) -> Result<Vec<Listed>, sqlx::Error> {
    let rows = sqlx::query("SELECT * FROM calendar.event ORDER BY starts_at, team, id")
        .fetch_all(db)
        .await?;
    rows.into_iter().map(listed).collect()
}

fn listed(row: PgRow) -> Result<Listed, sqlx::Error> {
    let time = |column| {
        row.try_get::<DateTime<Utc>, _>(column)
            .map(|time| time.with_timezone(&zone::club()))
    };
    Ok(Listed {
        id: row.try_get("id")?,
        origin: row.try_get("origin")?,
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
        home: row.try_get("home")?,
        away: row.try_get("away")?,
        series: row.try_get("series")?,
        title: row.try_get("title")?,
        starts_at: time("starts_at")?,
        ends_at: time("ends_at")?,
        all_day: row.try_get("all_day")?,
        gathers_at: time("gathers_at")?,
        venue: row.try_get("venue")?,
    })
}
