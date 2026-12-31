//! Where the events of the calendar come from: the source kind and its
//! settings, and what reading a feed of it gives.

use std::fmt;

use chrono::{DateTime, NaiveDate, TimeDelta, Utc};
use chrono_tz::Tz;
use skali_module_api::serde::{Deserialize, Serialize, Serializer};

use crate::why::Why;
use crate::{ical, svenskalag};

const DEFAULT_PRACTICE_WORD: &str = "träning";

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

/// A source as it is stored and listed.
#[derive(Debug, Serialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct SourceRecord {
    pub id: i64,
    pub name: String,
    /// Whether `skali tick` syncs it.
    pub sync_daily: bool,
    #[serde(flatten)]
    pub source: Source,
    /// How many imported events are stored for it.
    pub events: i64,
}

impl SourceRecord {
    /// Leaves the calendar address out of what is printed of the source.
    pub fn hide_address(&mut self) {
        let Source::Svenskalag(settings) = &mut self.source;
        settings.url.clear();
    }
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
    /// Plain words that mark a title as a practice.
    #[serde(default = "default_practice_words")]
    pub practice_words: Vec<String>,
}

// The address can carry a private key, so no debug output shows it
impl fmt::Debug for Svenskalag {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Svenskalag")
            .field("team_suffix", &self.team_suffix)
            .field("cup_words", &self.cup_words)
            .field("practice_words", &self.practice_words)
            .finish_non_exhaustive()
    }
}

pub fn default_practice_words() -> Vec<String> {
    vec![DEFAULT_PRACTICE_WORD.to_string()]
}

/// The events of a feed from a day on, and what was left out.
#[derive(Debug, Serialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Feed {
    /// The first day of the window, which has no end.
    pub from: NaiveDate,
    /// The earliest first. A preview prints what they change instead.
    #[serde(skip)]
    pub events: Vec<Event>,
    /// Events that cannot be read.
    pub skipped: Vec<Skipped>,
    /// How many events are on days before the window.
    pub outside_window: usize,
}

/// An event as a source gives it, its times in skali's timezone.
#[derive(Clone, PartialEq, Serialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Event {
    /// What the source calls the event.
    #[serde(serialize_with = "no_link")]
    pub source_ref: String,
    pub kind: Kind,
    pub status: Status,
    /// Empty for a club event.
    pub team: String,
    pub home: Option<String>,
    pub away: Option<String>,
    pub series: Option<String>,
    /// Empty when the title is clear.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub game_mark: Option<GameMark>,
    pub title: String,
    pub starts_at: DateTime<Tz>,
    pub ends_at: DateTime<Tz>,
    pub all_day: bool,
    pub gathers_at: DateTime<Tz>,
    pub venue: String,
    /// Free text of many people: it is stored and printed nowhere.
    #[serde(skip_serializing)]
    pub description: String,
}

impl Event {
    /// Takes over what a user has marked the stored event as, for as long as
    /// its title is the same.
    pub fn keep_mark(&mut self, stored: &Event) {
        let marked = matches!(stored.game_mark, Some(GameMark::Game | GameMark::NotGame));
        if marked && self.title == stored.title {
            self.kind = stored.kind;
            self.home.clone_from(&stored.home);
            self.away.clone_from(&stored.away);
            self.series.clone_from(&stored.series);
            self.game_mark = stored.game_mark;
        }
    }
}

// The description is left out of debug output, which can end up in a log
impl fmt::Debug for Event {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Event")
            .field("kind", &self.kind)
            .field("team", &self.team)
            .field("title", &self.title)
            .field("starts_at", &self.starts_at)
            .finish_non_exhaustive()
    }
}

/// A reference can be an address, which may be the feed's own.
fn no_link<S: Serializer>(source_ref: &str, serializer: S) -> Result<S::Ok, S::Error> {
    let hidden = source_ref.contains("://");
    serializer.serialize_str(if hidden { "[link]" } else { source_ref })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(crate = "skali_module_api::serde", rename_all = "lowercase")]
pub enum Kind {
    Match,
    Cup,
    Practice,
    Event,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(crate = "skali_module_api::serde", rename_all = "lowercase")]
pub enum Status {
    Scheduled,
    Cancelled,
}

/// What is known of an event whose title may name a game.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(crate = "skali_module_api::serde", rename_all = "snake_case")]
pub enum GameMark {
    /// Nobody has said: the event is tagged.
    Maybe,
    Game,
    NotGame,
}

impl GameMark {
    pub fn as_str(self) -> &'static str {
        match self {
            GameMark::Maybe => "maybe",
            GameMark::Game => "game",
            GameMark::NotGame => "not_game",
        }
    }
}

/// An event that was left out.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Skipped {
    /// Empty when the event has no uid.
    #[serde(skip)]
    pub source_ref: String,
    pub title: String,
    pub date: Option<NaiveDate>,
    pub reason: Reason,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(crate = "skali_module_api::serde", rename_all = "snake_case")]
pub enum Reason {
    NoStart,
    NoUid,
    /// Another event of the feed has the same uid.
    SameUid,
    /// The event repeats (RRULE).
    #[serde(rename = "recurrence_not_understood")]
    Recurring,
}

/// Why a feed could not be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FeedError {
    Unreadable(ical::Unreadable),
}

impl From<FeedError> for Why {
    fn from(error: FeedError) -> Self {
        match error {
            FeedError::Unreadable(ical::Unreadable::NotACalendar) => Why::NotACalendar,
            FeedError::Unreadable(ical::Unreadable::NotUtf8) => Why::NotUtf8,
        }
    }
}

impl fmt::Display for FeedError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        Why::from(*self).fmt(f)
    }
}

/// Why a source is not accepted. It names no value: what was typed can
/// carry a private key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Invalid {
    UrlNotHttps,
}

impl Kind {
    /// The kind as it is stored.
    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Match => "match",
            Kind::Cup => "cup",
            Kind::Practice => "practice",
            Kind::Event => "event",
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

    /// The events of a feed of this source as seen at `now`: those from 30
    /// days before today on, with no end. The feed's local times, and today,
    /// are of `timezone`.
    pub fn events(&self, feed: &[u8], now: DateTime<Utc>, timezone: Tz) -> Result<Feed, FeedError> {
        let Source::Svenskalag(settings) = self;
        let from = now.with_timezone(&timezone).date_naive() - TimeDelta::days(30);
        let events = ical::parse(feed).map_err(FeedError::Unreadable)?;
        Ok(svenskalag::events(&events, settings, timezone, from))
    }

    /// The source as it is stored, if its settings are accepted.
    pub fn checked(self) -> Result<Source, Invalid> {
        let Source::Svenskalag(settings) = self;
        let url = https(&settings.url).ok_or(Invalid::UrlNotHttps)?;
        Ok(Source::Svenskalag(Svenskalag {
            url,
            team_suffix: settings.team_suffix.trim().to_string(),
            cup_words: words(&settings.cup_words),
            practice_words: words(&settings.practice_words),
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

    fn source(url: &str) -> Source {
        Source::Svenskalag(Svenskalag {
            url: url.into(),
            team_suffix: " Example Club ".into(),
            cup_words: vec![" Cup ".into(), "".into(), "Summer games, Final".into()],
            practice_words: vec![" Practice, Drill ".into()],
        })
    }

    #[test]
    fn only_https_and_webcal_addresses_are_accepted() {
        let stored = |url| {
            let Source::Svenskalag(stored) = source(url).checked()?;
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
    }

    #[test]
    fn suffix_and_words_are_kept_as_plain_words() {
        let checked = source("https://calendar.example/a").checked();
        let Ok(Source::Svenskalag(stored)) = checked else {
            panic!("refused")
        };
        assert_eq!(
            (
                stored.team_suffix.as_str(),
                stored.cup_words,
                stored.practice_words
            ),
            (
                "Example Club",
                vec!["Cup".into(), "Summer games".into(), "Final".into()],
                vec!["Practice".into(), "Drill".into()]
            )
        );
    }

    #[test]
    fn debug_output_leaves_the_address_out() {
        let shown = format!("{:?}", source("https://calendar.example/?key=k3y"));
        assert!(!shown.contains("k3y"), "{shown}");
    }
}
