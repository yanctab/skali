//! Where the games of a season come from: the source kind and its settings.

use std::fmt;

use chrono_tz::Tz;
use skali_module_api::serde::{Deserialize, Serialize};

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

/// Why a source is not accepted. It names no value: what was typed can
/// carry a private key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Invalid {
    UrlNotHttps,
    TimezoneUnknown,
}

impl Source {
    /// The name of its kind, as it is stored.
    pub fn kind(&self) -> &'static str {
        match self {
            Source::Svenskalag(_) => "svenskalag",
        }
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
