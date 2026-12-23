//! What a season is: half a year.

use chrono::NaiveDate;

/// Which half of the year a season is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Half {
    Spring,
    Autumn,
}

impl Half {
    /// The first and last day of this half of `year`; none for a year no
    /// date can be made of.
    pub fn dates(self, year: i32) -> Option<(NaiveDate, NaiveDate)> {
        let (first, last) = match self {
            Half::Spring => ((1, 1), (6, 30)),
            Half::Autumn => ((7, 1), (12, 31)),
        };
        let day = |(month, day)| NaiveDate::from_ymd_opt(year, month, day);
        Some((day(first)?, day(last)?))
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
}
