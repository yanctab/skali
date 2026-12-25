//! Which pages a run fetches. Pure.

use chrono::{DateTime, Days, TimeDelta, Utc};
use skali_crawling::robots::{decoded, matches};

use crate::source::{Interval, Section, Source};

/// Whether a whole path is as the pattern says: `*` stands for any text,
/// `/` too.
fn is(path: &str, pattern: &str) -> bool {
    matches(&format!("{}$", decoded(pattern)), &decoded(path))
}

/// The first section with a pattern for the path.
pub fn section_of<'a>(path: &str, source: &'a Source) -> Option<&'a Section> {
    source
        .sections
        .iter()
        .find(|section| section.patterns.iter().any(|pattern| is(path, pattern)))
}

/// Whether an exclude leaves the path out.
pub fn excluded(path: &str, source: &Source) -> bool {
    source.excludes.iter().any(|pattern| is(path, pattern))
}

/// How long before its interval has run out a page is due already. A page is
/// `fetched` when its run started, so without it a daily run that starts a
/// little earlier than the one before would leave the daily pages a day.
const SLACK: TimeDelta = TimeDelta::minutes(10);

/// Whether a page last fetched at `fetched` is to be fetched again: its
/// interval has run out, or will within [`SLACK`], or all pages are asked for.
pub fn due(
    fetched: Option<DateTime<Utc>>,
    interval: Interval,
    now: DateTime<Utc>,
    all: bool,
) -> bool {
    let Some(fetched) = fetched else {
        return true;
    };
    let days = match interval {
        Interval::Day => 1,
        Interval::Week => 7,
        Interval::Month => 30,
        // An unknown one is never saved
        Interval::Once | Interval::Unknown => return all,
    };
    all || fetched
        .checked_add_days(Days::new(days))
        .is_some_and(|due| due - SLACK <= now)
}
