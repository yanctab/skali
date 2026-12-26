//! Which days the post is about.

use chrono::{DateTime, Datelike, Days, NaiveDate, Utc};
use chrono_tz::Tz;

/// The last day on or before `today` that is this day of the week, numbered
/// from 1 for Monday to 7 for Sunday.
pub fn last(weekday: i16, today: NaiveDate) -> NaiveDate {
    let back = (i64::from(today.weekday().number_from_monday()) - i64::from(weekday)).rem_euclid(7);
    today - Days::new(back.unsigned_abs())
}

/// The first Saturday and Sunday that start after `day`.
pub fn after(day: NaiveDate) -> (NaiveDate, NaiveDate) {
    // From a Saturday it is a week ahead, from a Sunday six days
    let ahead = (11 - u64::from(day.weekday().num_days_from_monday())) % 7 + 1;
    let saturday = day + Days::new(ahead);
    (saturday, saturday + Days::new(1))
}

/// The Saturday and Sunday of the weekend of the week that `now` is in, by
/// the dates of `tz`: from Monday to Friday the coming one, on Saturday and
/// Sunday the current one.
pub fn next(now: DateTime<Utc>, tz: Tz) -> (NaiveDate, NaiveDate) {
    let today = now.with_timezone(&tz).date_naive();
    let monday = today - Days::new(today.weekday().num_days_from_monday().into());
    (monday + Days::new(5), monday + Days::new(6))
}

#[cfg(test)]
mod tests {
    use chrono::{DateTime, NaiveDate, Utc};
    use chrono_tz::Europe::Stockholm;

    use super::*;

    fn at(instant: &str) -> DateTime<Utc> {
        instant.parse().unwrap()
    }

    fn weekend(saturday: &str, sunday: &str) -> (NaiveDate, NaiveDate) {
        (saturday.parse().unwrap(), sunday.parse().unwrap())
    }

    /// 16 and 17 August 2098 are a Saturday and a Sunday.
    #[test]
    fn next_gives_the_coming_weekend_and_on_a_weekend_the_current_one() {
        let given = [
            "2098-08-11T12:00:00Z", // Monday
            "2098-08-15T12:00:00Z", // Friday
            "2098-08-16T12:00:00Z", // Saturday
            "2098-08-17T12:00:00Z", // Sunday
            "2098-08-15T23:30:00Z", // Saturday in Stockholm
            "2098-08-17T23:30:00Z", // Monday in Stockholm
        ]
        .map(|instant| next(at(instant), Stockholm));
        let this = weekend("2098-08-16", "2098-08-17");
        let after = weekend("2098-08-23", "2098-08-24");
        assert_eq!(given, [this, this, this, this, this, after]);
    }
}
