//! Where the games of a season come from: the source kind and its settings,
//! and what reading a feed of it gives.

use std::fmt;

use chrono::{DateTime, NaiveDate, TimeDelta, Utc};
use chrono_tz::Tz;
use skali_module_api::serde::{Deserialize, Serialize, Serializer};

use crate::{ical, svenskalag};

const DEFAULT_TIMEZONE: &str = "Europe/Stockholm";

/// A source kind with its settings.
#[derive(Debug, Serialize, Deserialize)]
#[serde(
    crate = "skali_module_api::serde",
    tag = "kind",
    rename_all = "lowercase"
)]
pub enum Source {
    Svenskalag(Svenskalag),
}

/// What it takes to read a Svenskalag calendar.
#[derive(Serialize, Deserialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Svenskalag {
    /// The address of the calendar feed; it can carry a private key.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub url: String,
    #[serde(default)]
    pub team_suffix: String,
    /// Plain words that mark a title as a cup game.
    #[serde(default)]
    pub cup_words: Vec<String>,
    /// The timezone of the feed's local times.
    #[serde(default = "default_timezone")]
    pub timezone: String,
}

// The address can carry a private key, so no debug output shows it
impl fmt::Debug for Svenskalag {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Svenskalag")
            .field("team_suffix", &self.team_suffix)
            .field("cup_words", &self.cup_words)
            .field("timezone", &self.timezone)
            .finish_non_exhaustive()
    }
}

pub fn default_timezone() -> String {
    DEFAULT_TIMEZONE.to_string()
}

/// The games of a feed within a window of days, and what was left out.
#[derive(Debug, Serialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Games {
    pub from: NaiveDate,
    pub to: NaiveDate,
    /// The earliest first. A preview prints what they change instead.
    #[serde(skip)]
    pub games: Vec<Game>,
    /// Events that look like games but cannot be read as one.
    pub skipped: Vec<Skipped>,
    /// How many events are not games by their title, on the days of the
    /// window or without a readable start.
    pub other_events: usize,
    /// The titles of those events, for a preview to show what may have been
    /// missed.
    pub unrecognised: Vec<Unrecognised>,
    /// How many games are on days outside the window.
    pub outside_window: usize,
}

/// A title of events that are not games.
#[derive(Debug, Serialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Unrecognised {
    pub title: String,
    /// How many events have it.
    pub count: usize,
}

/// A game as a source gives it, its times in the source's timezone.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Game {
    /// What the source calls the event.
    #[serde(serialize_with = "no_link")]
    pub source_ref: String,
    pub kind: Kind,
    pub status: Status,
    pub team: String,
    pub home: Option<String>,
    pub away: Option<String>,
    pub series: Option<String>,
    pub title: String,
    pub starts_at: DateTime<Tz>,
    pub ends_at: DateTime<Tz>,
    pub all_day: bool,
    pub gathers_at: DateTime<Tz>,
    pub venue: String,
}

/// A reference can be an address, which may be the feed's own.
fn no_link<S: Serializer>(source_ref: &str, serializer: S) -> Result<S::Ok, S::Error> {
    let hidden = source_ref.contains("://");
    serializer.serialize_str(if hidden { "[link]" } else { source_ref })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(crate = "skali_module_api::serde", rename_all = "lowercase")]
pub enum Kind {
    Match,
    Cup,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(crate = "skali_module_api::serde", rename_all = "lowercase")]
pub enum Status {
    Scheduled,
    Cancelled,
}

/// An event that was left out although its title says it is a game.
#[derive(Debug, Serialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Skipped {
    /// Empty when the event has no uid.
    #[serde(skip)]
    pub source_ref: String,
    pub title: String,
    pub date: Option<NaiveDate>,
    pub reason: Reason,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(crate = "skali_module_api::serde", rename_all = "snake_case")]
pub enum Reason {
    NoStart,
    NoUid,
    NoTeam,
    /// Another game of the feed has the same uid.
    SameUid,
}

/// Why a feed could not be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FeedError {
    Unreadable(ical::Unreadable),
    /// The stored timezone is not one.
    TimezoneUnknown,
}

impl fmt::Display for FeedError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            FeedError::Unreadable(ical::Unreadable::NotACalendar) => {
                "the feed is not a calendar, or it is cut off"
            }
            FeedError::Unreadable(ical::Unreadable::NotUtf8) => "the feed is not UTF-8 text",
            FeedError::TimezoneUnknown => {
                "the season's timezone is not known: set its source again"
            }
        })
    }
}

/// Why a source is not accepted. It names no value: what was typed can
/// carry a private key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Invalid {
    UrlNotHttps,
    TimezoneUnknown,
}

impl Kind {
    /// The kind as it is stored.
    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Match => "match",
            Kind::Cup => "cup",
        }
    }
}

impl Status {
    /// The status as it is stored.
    pub fn as_str(self) -> &'static str {
        match self {
            Status::Scheduled => "scheduled",
            Status::Cancelled => "cancelled",
        }
    }
}

impl Source {
    /// The name of its kind, as it is stored.
    pub fn kind(&self) -> &'static str {
        match self {
            Source::Svenskalag(_) => "svenskalag",
        }
    }

    /// The address its feed is fetched from.
    pub fn url(&self) -> &str {
        let Source::Svenskalag(settings) = self;
        &settings.url
    }

    /// The timezone of its times; none when the stored one is not known.
    pub fn timezone(&self) -> Option<Tz> {
        let Source::Svenskalag(settings) = self;
        settings.timezone.parse().ok()
    }

    /// The games of a feed of this source for a season from `starts_on` to
    /// `ends_on`, as seen at `now`. The window starts 30 days before today,
    /// but not before the season does, and ends with it.
    pub fn games(
        &self,
        feed: &[u8],
        (starts_on, ends_on): (NaiveDate, NaiveDate),
        now: DateTime<Utc>,
    ) -> Result<Games, FeedError> {
        let Source::Svenskalag(settings) = self;
        let timezone = self.timezone().ok_or(FeedError::TimezoneUnknown)?;
        let today = now.with_timezone(&timezone).date_naive();
        let from = starts_on.max(today - TimeDelta::days(30));
        let events = ical::parse(feed).map_err(FeedError::Unreadable)?;
        Ok(svenskalag::games(
            &events,
            settings,
            timezone,
            (from, ends_on),
        ))
    }

    /// The source as it is stored, if its settings are accepted.
    pub fn checked(self) -> Result<Source, Invalid> {
        let Source::Svenskalag(settings) = self;
        let url = https(&settings.url).ok_or(Invalid::UrlNotHttps)?;
        let timezone = settings.timezone.trim();
        timezone
            .parse::<Tz>()
            .map_err(|_| Invalid::TimezoneUnknown)?;
        Ok(Source::Svenskalag(Svenskalag {
            url,
            team_suffix: settings.team_suffix.trim().to_string(),
            cup_words: words(&settings.cup_words),
            timezone: timezone.to_string(),
        }))
    }
}

/// An `https` or `webcal` address as `https`; none for anything else.
fn https(url: &str) -> Option<String> {
    let (scheme, rest) = url.trim().split_once("://")?;
    let known = ["https", "webcal"]
        .iter()
        .any(|known| scheme.eq_ignore_ascii_case(known));
    let host = rest.split(['/', '?', '#']).next()?;
    let broken = rest.contains(|c: char| c.is_whitespace() || c.is_control());
    (known && !host.is_empty() && !broken).then(|| format!("https://{rest}"))
}

/// The words of a list; a comma parts two of them, as in the form.
fn words(list: &[String]) -> Vec<String> {
    list.iter()
        .flat_map(|words| words.split(','))
        .map(str::trim)
        .filter(|word| !word.is_empty())
        .map(str::to_string)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn source(url: &str, timezone: &str) -> Source {
        Source::Svenskalag(Svenskalag {
            url: url.into(),
            team_suffix: " Example Club ".into(),
            cup_words: vec![" Cup ".into(), "".into(), "Summer games, Final".into()],
            timezone: timezone.into(),
        })
    }

    #[test]
    fn only_https_and_webcal_addresses_and_known_timezones_are_accepted() {
        let stored = |url| {
            let Source::Svenskalag(stored) = source(url, "Europe/Helsinki").checked()?;
            Ok(stored.url)
        };
        let https = Ok("https://calendar.example/a".to_string());
        assert_eq!(
            (
                stored(" webcal://calendar.example/a "),
                stored("WebCal://calendar.example/a"),
                stored("https://calendar.example/a"),
                stored("http://calendar.example/a"),
                stored("calendar.example/a"),
                stored("https://"),
                stored("https://calendar.example/a b"),
            ),
            (
                https.clone(),
                https.clone(),
                https,
                Err(Invalid::UrlNotHttps),
                Err(Invalid::UrlNotHttps),
                Err(Invalid::UrlNotHttps),
                Err(Invalid::UrlNotHttps)
            )
        );
        let unknown = source("https://calendar.example/a", "Europe/Nowhere").checked();
        assert_eq!(unknown.err(), Some(Invalid::TimezoneUnknown));
    }

    #[test]
    fn suffix_and_cup_words_are_kept_as_plain_words() {
        let checked = source("https://calendar.example/a", "Europe/Stockholm").checked();
        let Ok(Source::Svenskalag(stored)) = checked else {
            panic!("refused")
        };
        assert_eq!(
            (stored.team_suffix.as_str(), stored.cup_words),
            (
                "Example Club",
                vec!["Cup".into(), "Summer games".into(), "Final".into()]
            )
        );
    }

    #[test]
    fn debug_output_leaves_the_address_out() {
        let shown = format!("{:?}", source("https://calendar.example/?key=k3y", "UTC"));
        assert!(!shown.contains("k3y"), "{shown}");
    }
}
