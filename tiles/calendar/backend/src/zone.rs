//! skali's one timezone (ADR 0030), as the calendar tells times in it.

use chrono::{DateTime, NaiveDate, Utc};
use chrono_tz::Tz;
use skali_module_api::Ctx;

/// The timezone of the club: the one an admin has set for skali.
pub fn of(ctx: &Ctx) -> Tz {
    named(ctx.timezone().name())
}

/// The zone with that name. The calendar's tz database can be of another
/// version than the server's, so it may not know the name.
fn named(name: &str) -> Tz {
    name.parse().unwrap_or_else(|_| {
        tracing::error!(
            timezone = name,
            "the calendar does not know skali's timezone; Europe/Stockholm applies"
        );
        Tz::Europe__Stockholm
    })
}

/// The club's timezone.
pub fn club() -> Tz {
    Tz::Europe__Stockholm
}

/// The club's date at `now`.
pub fn today(now: DateTime<Utc>) -> NaiveDate {
    now.with_timezone(&club()).date_naive()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_unknown_name_is_logged_and_read_as_stockholm() {
        let logs = skali_testing::record_logs();
        assert_eq!(named("Europe/Nowhere"), Tz::Europe__Stockholm);
        assert!(logs.text().contains("Europe/Nowhere"));
    }
}
