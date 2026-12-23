//! What a season is: half a year.

use std::fmt;

use chrono::NaiveDate;
use skali_module_api::serde::{Deserialize, Serialize};

use crate::source::Source;

/// Which half of the year a season is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(crate = "skali_module_api::serde", rename_all = "lowercase")]
pub enum Half {
    Spring,
    Autumn,
}

/// A season as it is stored and listed.
#[derive(Debug, Serialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Season {
    pub id: i64,
    pub name: String,
    pub half: Half,
    pub year: i32,
    pub starts_on: NaiveDate,
    pub ends_on: NaiveDate,
    /// None until an admin has chosen it.
    pub source: Option<Source>,
    /// The planned syncs, the earliest first.
    pub sync_dates: Vec<SyncDate>,
    /// How many games are stored for it.
    pub games: i64,
}

/// A date a season is planned to sync on.
#[derive(Debug, Serialize, Deserialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct SyncDate {
    pub date: NaiveDate,
    pub status: SyncStatus,
    /// The run that settled it, when a tick has synced for it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run_id: Option<i64>,
}

/// The date, followed by its status when it is no longer just planned.
impl fmt::Display for SyncDate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let status = match self.status {
            SyncStatus::Planned => "",
            SyncStatus::Done => " (done)",
            SyncStatus::Failed => " (failed)",
        };
        write!(f, "{}{status}", self.date)
    }
}

/// How far a planned sync has come.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(crate = "skali_module_api::serde", rename_all = "lowercase")]
pub enum SyncStatus {
    Planned,
    Done,
    Failed,
}

impl SyncStatus {
    /// The status as it is stored.
    pub fn as_str(self) -> &'static str {
        match self {
            SyncStatus::Planned => "planned",
            SyncStatus::Done => "done",
            SyncStatus::Failed => "failed",
        }
    }
}

impl Season {
    /// Leaves the calendar address out of what is printed of the season.
    pub fn hide_address(&mut self) {
        if let Some(Source::Svenskalag(settings)) = &mut self.source {
            settings.url.clear();
        }
    }
}

/// The years a season can be in: the default name keeps two digits. Its
/// planned syncs are in them too.
pub const YEARS: std::ops::RangeInclusive<i32> = 2000..=2099;

impl Half {
    /// The half as it is stored.
    pub fn as_str(self) -> &'static str {
        match self {
            Half::Spring => "spring",
            Half::Autumn => "autumn",
        }
    }

    /// The first and last day of this half of `year`; none for a year no
    /// season can be in.
    pub fn dates(self, year: i32) -> Option<(NaiveDate, NaiveDate)> {
        if !YEARS.contains(&year) {
            return None;
        }
        let (first, last) = match self {
            Half::Spring => ((1, 1), (6, 30)),
            Half::Autumn => ((7, 1), (12, 31)),
        };
        let day = |(month, day)| NaiveDate::from_ymd_opt(year, month, day);
        Some((day(first)?, day(last)?))
    }

    /// The dates a new season of this half of `year` is planned to sync on:
    /// its start and the first day of its fourth month, without those before
    /// `today`.
    pub fn default_sync_dates(self, year: i32, today: NaiveDate) -> Vec<NaiveDate> {
        let months = match self {
            Half::Spring => [1, 4],
            Half::Autumn => [7, 10],
        };
        months
            .into_iter()
            .filter_map(|month| NaiveDate::from_ymd_opt(year, month, 1))
            .filter(|date| *date >= today)
            .collect()
    }

    /// What a season is called unless the admin says otherwise: `VT-28`,
    /// `HT-27`.
    pub fn default_name(self, year: i32) -> String {
        let term = match self {
            Half::Spring => "VT",
            Half::Autumn => "HT",
        };
        format!("{term}-{:02}", year.rem_euclid(100))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_half_year_gives_the_dates_and_the_default_name() {
        let day = |y, m, d| NaiveDate::from_ymd_opt(y, m, d).unwrap();
        let spring = (Half::Spring.dates(2028), Half::Spring.default_name(2028));
        let autumn = (Half::Autumn.dates(2027), Half::Autumn.default_name(2027));
        assert_eq!(
            (spring, autumn),
            (
                (Some((day(2028, 1, 1), day(2028, 6, 30))), "VT-28".into()),
                (Some((day(2027, 7, 1), day(2027, 12, 31))), "HT-27".into())
            )
        );
    }

    #[test]
    fn the_default_sync_dates_are_the_start_and_the_first_day_of_the_fourth_month() {
        let day = |y, m, d| NaiveDate::from_ymd_opt(y, m, d).unwrap();
        let today = day(2027, 1, 1);
        assert_eq!(
            (
                Half::Autumn.default_sync_dates(2027, today),
                Half::Spring.default_sync_dates(2028, today)
            ),
            (
                vec![day(2027, 7, 1), day(2027, 10, 1)],
                vec![day(2028, 1, 1), day(2028, 4, 1)]
            )
        );
    }

    #[test]
    fn default_sync_dates_before_today_are_left_out_and_today_is_kept() {
        let day = |m, d| NaiveDate::from_ymd_opt(2027, m, d).unwrap();
        let planned = |today| Half::Autumn.default_sync_dates(2027, today);
        assert_eq!(
            (planned(day(7, 1)), planned(day(7, 2)), planned(day(10, 2))),
            (vec![day(7, 1), day(10, 1)], vec![day(10, 1)], vec![])
        );
    }
}
