//! The club's timezone.

use chrono::{DateTime, NaiveDate, Utc};
use chrono_tz::Tz;

/// The timezone of the club. It is global to skali, not this module's: a
/// later PRD makes it a setting of the server, read through the contract.
pub fn club() -> Tz {
    chrono_tz::Europe::Stockholm
}

/// The club's date at `now`.
pub fn today(now: DateTime<Utc>) -> NaiveDate {
    now.with_timezone(&club()).date_naive()
}
