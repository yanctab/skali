//! The seasons: half years that are computed, never stored. `VT-26` is
//! 1 January to 30 June 2026, and `HT-26` is 1 July to 31 December.

use chrono::NaiveDate;

/// The first and last day of the season with this name; none when it is not
/// the name of one.
pub fn dates(name: &str) -> Option<(NaiveDate, NaiveDate)> {
    let (half, year) = name.split_once('-')?;
    if year.len() != 2 || !year.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let year = 2000 + year.parse::<i32>().ok()?;
    let day = |month, day| NaiveDate::from_ymd_opt(year, month, day);
    match half {
        "VT" => Some((day(1, 1)?, day(6, 30)?)),
        "HT" => Some((day(7, 1)?, day(12, 31)?)),
        _ => None,
    }
}
