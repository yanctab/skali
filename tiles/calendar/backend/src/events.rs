//! The stored events, as a reader of the calendar gets them.

use chrono::{DateTime, NaiveDate, Utc};
use chrono_tz::Tz;
use skali_module_api::serde::Serialize;
use skali_module_api::sqlx::{self, postgres::PgRow, PgExecutor, Row};
use skali_module_api::Ctx;

use crate::source::{Kind, Status};
use crate::zone;

/// An event as the read API and the MCP tools answer it: nothing of its
/// source, and not the description, which is free text of many people and is
/// read one event at a time, by [`description`].
#[derive(Debug, Clone, Serialize)]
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
    /// Tagged "may be a game": its title has two sides, and nobody has said
    /// whether it is one.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub maybe_game: bool,
    /// A user has said whether it is a game, which can be taken back.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub marked: bool,
    /// A match or a cup that was written without one is called by its teams.
    pub title: String,
    /// Times are told in the club's timezone.
    pub starts_at: DateTime<Tz>,
    /// For an all-day event, the midnight after its last day.
    pub ends_at: DateTime<Tz>,
    pub all_day: bool,
    pub gathers_at: DateTime<Tz>,
    pub venue: String,
}

/// Which events to list: those that match everything that is given.
#[derive(Debug)]
pub struct Filter {
    /// Team names, ignoring case; every team when empty.
    pub teams: Vec<String>,
    /// Whether club events, those without a team, are listed.
    pub club: bool,
    /// Every kind when none; none of them when the list is empty.
    pub kinds: Option<Vec<Kind>>,
    /// `svenskalag` or `manual`.
    pub origin: Option<&'static str>,
    /// Scheduled and cancelled alike when none.
    pub status: Option<Status>,
    /// The first and last day of the period, both included, in the club's
    /// timezone. An event is on every day from its start to its end, and is
    /// listed when one of them is in the period.
    pub from: Option<NaiveDate>,
    pub to: Option<NaiveDate>,
    /// Only events that ended before this day. A page of them is taken from
    /// the latest back.
    pub before: Option<NaiveDate>,
    /// How many to give at most; all of them when none.
    pub limit: Option<i64>,
    /// How many to pass over before the first one given.
    pub offset: i64,
    /// Only these events; every one when none.
    pub ids: Option<Vec<i64>>,
}

/// One page of events.
#[derive(Debug)]
pub struct Page {
    /// The earliest first.
    pub events: Vec<Listed>,
    /// Whether the filter has more of them beyond this page.
    pub more: bool,
}

/// The stored events that the filter asks for.
pub async fn list(ctx: &Ctx, filter: &Filter) -> Result<Page, sqlx::Error> {
    let given = |values: Vec<String>| (!values.is_empty()).then_some(values);
    let kinds = filter.kinds.as_deref().map(names);
    let order = match filter.before {
        Some(_) => "DESC",
        None => "ASC",
    };
    let query = format!(
        "SELECT * FROM calendar.event
         WHERE ($1::text[] IS NULL OR team = ''
                OR lower(team) IN (SELECT lower(asked) FROM unnest($1) AS asked))
           AND ($2 OR team <> '')
           AND ($3::text[] IS NULL OR kind = ANY($3))
           AND ($4::text IS NULL OR origin = $4)
           -- The last day: an end at midnight belongs to the day before
           AND ($5::date IS NULL OR (greatest(starts_at, ends_at - interval '1 microsecond')
                   AT TIME ZONE $7)::date >= $5)
           AND ($6::date IS NULL OR (starts_at AT TIME ZONE $7)::date <= $6)
           AND ($8::date IS NULL OR (greatest(starts_at, ends_at - interval '1 microsecond')
                   AT TIME ZONE $7)::date < $8)
           AND ($11::text IS NULL OR status = $11)
           AND ($12::bigint[] IS NULL OR id = ANY($12))
         ORDER BY starts_at {order}, team {order}, id {order}
         LIMIT $9 OFFSET $10"
    );
    let rows = sqlx::query(&query)
        .bind(given(filter.teams.clone()))
        .bind(filter.club)
        .bind(kinds)
        .bind(filter.origin)
        .bind(filter.from)
        .bind(filter.to)
        .bind(ctx.timezone().name())
        .bind(filter.before)
        // One more than asked for tells whether there is more
        .bind(filter.limit.map(|limit| limit + 1))
        .bind(filter.offset)
        .bind(filter.status.map(Status::as_str))
        .bind(filter.ids.as_deref())
        .fetch_all(ctx.db())
        .await?;
    let timezone = zone::of(ctx);
    let mut events = rows
        .into_iter()
        .map(|row| listed(row, timezone))
        .collect::<Result<Vec<_>, _>>()?;
    let limit = filter.limit.map_or(events.len(), |limit| limit as usize);
    let more = events.len() > limit;
    events.truncate(limit);
    if filter.before.is_some() {
        events.reverse();
    }
    Ok(Page { events, more })
}

fn names(kinds: &[Kind]) -> Vec<String> {
    kinds.iter().map(|kind| kind.as_str().to_string()).collect()
}

/// An event with what only one who changes it reads.
pub struct Stored {
    pub event: Listed,
    pub description: String,
    /// The title as it was written: empty for a game called by its teams.
    pub own_title: String,
}

/// The event with that id.
pub async fn by_id(ctx: &Ctx, id: i64) -> Result<Option<Stored>, sqlx::Error> {
    let row = sqlx::query("SELECT * FROM calendar.event WHERE id = $1")
        .bind(id)
        .fetch_optional(ctx.db())
        .await?;
    row.map(|row| {
        Ok(Stored {
            description: row.try_get("description")?,
            own_title: row.try_get("title")?,
            event: listed(row, zone::of(ctx))?,
        })
    })
    .transpose()
}

/// The description of the event with that id, if it is of one of these kinds,
/// or of any kind when none.
pub async fn description(
    db: impl PgExecutor<'_>,
    id: i64,
    kinds: Option<&[Kind]>,
) -> Result<Option<String>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT description FROM calendar.event
         WHERE id = $1 AND ($2::text[] IS NULL OR kind = ANY($2))",
    )
    .bind(id)
    .bind(kinds.map(names))
    .fetch_optional(db)
    .await
}

/// The team, first day and last day of every stored event of these kinds, or
/// of every kind when none, in the club's timezone.
pub async fn days(
    ctx: &Ctx,
    kinds: Option<&[Kind]>,
) -> Result<Vec<(String, NaiveDate, NaiveDate)>, sqlx::Error> {
    sqlx::query_as(
        "SELECT team, (starts_at AT TIME ZONE $1)::date,
             (greatest(starts_at, ends_at - interval '1 microsecond') AT TIME ZONE $1)::date
         FROM calendar.event
         WHERE $2::text[] IS NULL OR kind = ANY($2)",
    )
    .bind(ctx.timezone().name())
    .bind(kinds.map(names))
    .fetch_all(ctx.db())
    .await
}

/// The names of the teams that have events of these kinds, or of any kind when
/// none, each once, sorted.
pub async fn teams(
    db: impl PgExecutor<'_>,
    kinds: Option<&[Kind]>,
) -> Result<Vec<String>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT DISTINCT team FROM calendar.event
         WHERE team <> '' AND ($1::text[] IS NULL OR kind = ANY($1))
         ORDER BY team",
    )
    .bind(kinds.map(names))
    .fetch_all(db)
    .await
}

fn listed(row: PgRow, timezone: Tz) -> Result<Listed, sqlx::Error> {
    let time = |column| {
        row.try_get::<DateTime<Utc>, _>(column)
            .map(|time| time.with_timezone(&timezone))
    };
    let home: Option<String> = row.try_get("home")?;
    let away: Option<String> = row.try_get("away")?;
    let mut title: String = row.try_get("title")?;
    if let (true, Some(home), Some(away)) = (title.is_empty(), &home, &away) {
        title = format!("{home} – {away}");
    }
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
        home,
        away,
        series: row.try_get("series")?,
        maybe_game: row.try_get::<Option<&str>, _>("game_mark")? == Some("maybe"),
        marked: matches!(
            row.try_get::<Option<&str>, _>("game_mark")?,
            Some("game" | "not_game")
        ),
        title,
        starts_at: time("starts_at")?,
        ends_at: time("ends_at")?,
        all_day: row.try_get("all_day")?,
        gathers_at: time("gathers_at")?,
        venue: row.try_get("venue")?,
    })
}
