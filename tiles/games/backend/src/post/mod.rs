//! The weekend post: next weekend's games, made ready to post (ADR 0024).

pub(crate) mod api;
mod auto;
pub(crate) mod cli;
pub(crate) mod image;
mod layout;
mod look;
mod names;
mod render;
pub(crate) mod routes;
pub(crate) mod rows;
mod sample;
mod saved;
pub(crate) mod settings;
mod template;
mod weekend;

use chrono::{NaiveDate, NaiveTime, Utc};
use chrono_tz::Tz;
use skali_module_api::axum::http::StatusCode;
use skali_module_api::axum::response::{IntoResponse, Response};
use skali_module_api::axum::Json;
use skali_module_api::serde_json::json;
use skali_module_api::{sqlx, Ctx};

use crate::api as games_api;
use crate::season::Season;

/// The timezone of the season that covers `today`, else the games' own
/// fallback.
fn zone_of(seasons: &[Season], today: NaiveDate) -> Tz {
    seasons
        .iter()
        .find(|season| (season.starts_on..=season.ends_on).contains(&today))
        .map_or(chrono_tz::Europe::Stockholm, games_api::timezone_of)
}

/// The timezone the weekend is told in.
async fn zone(ctx: &Ctx) -> Result<Tz, sqlx::Error> {
    Ok(zone_of(&games_api::seasons(ctx).await?, games_api::today()))
}

/// The weekend of `date`, or without one next weekend.
pub(crate) async fn weekend_of(
    ctx: &Ctx,
    date: Option<NaiveDate>,
) -> Result<(NaiveDate, NaiveDate), sqlx::Error> {
    Ok(match date {
        // The weekend of the week of that date, whatever the timezone
        Some(date) => weekend::next(date.and_time(NaiveTime::MIN).and_utc(), Tz::UTC),
        None => weekend::next(Utc::now(), zone(ctx).await?),
    })
}

/// `GET /weekend-post/weekend`: the two days of next weekend.
pub async fn weekend(ctx: Ctx) -> Response {
    let Ok(zone) = zone(&ctx).await else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    let (saturday, sunday) = weekend::next(Utc::now(), zone);
    Json(json!({ "saturday": saturday, "sunday": sunday })).into_response()
}

#[cfg(test)]
mod tests {
    use chrono::NaiveDate;
    use chrono_tz::{Europe, Pacific, Tz};
    use skali_module_api::serde_json::{from_value, json};

    use super::*;
    use crate::season::{Half, Season};

    fn day(day: &str) -> NaiveDate {
        day.parse().unwrap()
    }

    /// The autumn of 2098, with its calendar in `timezone`.
    fn season(timezone: &str) -> Season {
        let source = json!({
            "kind": "svenskalag",
            "url": "https://calendar.example/feed.ics",
            "timezone": timezone,
        });
        Season {
            id: 1,
            name: "HT-98".into(),
            half: Half::Autumn,
            year: 2098,
            starts_on: day("2098-07-01"),
            ends_on: day("2098-12-31"),
            source: Some(from_value(source).unwrap()),
            sync_dates: Vec::new(),
            games: 0,
        }
    }

    #[test]
    fn the_zone_is_that_of_the_season_covering_today_else_stockholm() {
        let seasons = [season("Pacific/Auckland")];
        let zones = ["2098-06-30", "2098-07-01", "2098-12-31", "2099-01-01"]
            .map(|today| zone_of(&seasons, day(today)));
        let (there, fallback): (Tz, Tz) = (Pacific::Auckland, Europe::Stockholm);
        assert_eq!(zones, [fallback, there, there, fallback]);
    }
}
