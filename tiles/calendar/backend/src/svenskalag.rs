//! What each event of a Svenskalag calendar says.

use std::collections::HashSet;

use chrono::{DateTime, NaiveDate, NaiveDateTime, NaiveTime, TimeDelta, TimeZone};
use chrono_tz::Tz;

use crate::ical::{Event as Read, When};
use crate::source::{Event, Feed, GameMark, Kind, Reason, Skipped, Status, Svenskalag};

/// The events that start on `from` or later.
pub fn events(read: &[Read], settings: &Svenskalag, timezone: Tz, from: NaiveDate) -> Feed {
    let mut found = Feed {
        from,
        events: Vec::new(),
        skipped: Vec::new(),
        outside_window: 0,
    };
    let mut seen = HashSet::new();
    for event in read {
        let title = plain(&event.title);
        let start = event.start.and_then(|start| instant(start, timezone));
        let date = start.map(|start| start.date_naive());
        // An event without a date stays, so that it is said and not lost. So
        // does one that repeats: it may repeat into the window
        if !event.recurring && date.is_some_and(|date| date < from) {
            found.outside_window += 1;
            continue;
        }
        let mut skip = |reason| {
            found.skipped.push(Skipped {
                source_ref: event.uid.clone(),
                title: title.clone(),
                date,
                reason,
            })
        };
        if event.recurring {
            skip(Reason::Recurring);
            continue;
        }
        let (Some(start), Some(date)) = (start, date) else {
            skip(Reason::NoStart);
            continue;
        };
        if event.uid.is_empty() {
            skip(Reason::NoUid);
            continue;
        }
        if !seen.insert(&event.uid) {
            skip(Reason::SameUid);
            continue;
        }
        let kind = kind(&title, &settings.cup_words, &settings.practice_words);
        let (before, team) = team(&title, &settings.team_suffix);
        let all_day = matches!(event.start, Some(When::Date(_)));
        let ends_at = event
            .end
            .and_then(|end| instant(end, timezone))
            .filter(|end| *end >= start)
            .or_else(|| match all_day {
                true => local(date.succ_opt()?.and_time(NaiveTime::MIN), timezone),
                false => Some(start + TimeDelta::hours(1)),
            })
            .unwrap_or(start);
        let gathers_at = gathering(&event.description)
            .and_then(|time| local(date.and_time(time), timezone))
            .unwrap_or(start);
        let (mut home, mut away, series) = sides(before);
        let mut game_mark = None;
        if let Some((left, right)) = two_sides(before).filter(|_| kind == Kind::Event) {
            (home, away) = (Some(left), Some(right));
            game_mark = Some(GameMark::Maybe);
        }
        found.events.push(Event {
            source_ref: event.uid.clone(),
            kind,
            status: match event.status.eq_ignore_ascii_case("CANCELLED") {
                true => Status::Cancelled,
                false => Status::Scheduled,
            },
            team: team.to_string(),
            home,
            away,
            series,
            game_mark,
            title: before.to_string(),
            starts_at: start,
            ends_at,
            all_day,
            gathers_at,
            venue: plain(&event.location),
            description: description(&event.description),
        });
    }
    found.events.sort_by_key(|event| event.starts_at);
    found
}

/// A text of the feed on one line, without control characters and without
/// links: the feed's own address carries a key.
fn plain(text: &str) -> String {
    let words = text.split_whitespace().filter(|word| !is_link(word));
    let text = words.collect::<Vec<_>>().join(" ");
    text.chars().filter(|c| !c.is_control()).collect()
}

fn is_link(word: &str) -> bool {
    let word = word.trim_start_matches(['(', '<', '[', '"']);
    word.contains("://") || word.to_ascii_lowercase().starts_with("www.")
}

/// The description, line by line, without links and without Svenskalag's
/// footer: that starts at the first line that names `svenskalag.se`, and a
/// ruled line before it goes with it.
fn description(text: &str) -> String {
    let mut lines: Vec<String> = text
        .lines()
        .take_while(|line| !line.to_lowercase().contains("svenskalag.se"))
        .map(plain)
        .collect();
    let ruled = |line: &String| line.chars().all(|c| matches!(c, '-' | '_' | '=' | ' '));
    while lines.last().is_some_and(ruled) {
        lines.pop();
    }
    lines.join("\n").trim().to_string()
}

/// What the title says an event is. A cup word counts first: it is there to
/// mark the cup games.
fn kind(title: &str, cup_words: &[String], practice_words: &[String]) -> Kind {
    let lower = title.to_lowercase();
    let has = |words: &[String]| {
        words
            .iter()
            .any(|word| lower.contains(&word.to_lowercase()))
    };
    if has(cup_words) {
        Kind::Cup
    } else if title.starts_with("Match") {
        Kind::Match
    } else if has(practice_words) {
        Kind::Practice
    } else {
        Kind::Event
    }
}

/// The text before the last `//`, and the team after it: empty for a club
/// event, which is also what a title without `//` is.
fn team<'a>(title: &'a str, suffix: &str) -> (&'a str, &'a str) {
    let Some((before, team)) = title.rsplit_once("//") else {
        return (title.trim(), "");
    };
    // The hyphen that joins the suffix to the name may be entered with it or
    // left out of it
    let suffix = suffix.trim_start_matches('-').trim_start();
    let team = team.trim();
    let team = match team.strip_suffix(suffix).filter(|_| !suffix.is_empty()) {
        Some(name) => name.trim().trim_end_matches('-').trim_end(),
        None => team,
    };
    (before.trim(), team)
}

type Sides = (Option<String>, Option<String>, Option<String>);

/// Home, away and series of `Match: A - B (series)`.
fn sides(title: &str) -> Sides {
    let Some(rest) = title.strip_prefix("Match:") else {
        return (None, None, None);
    };
    let (rest, series) = last_in_parentheses(rest.trim());
    let (home, away) = match rest.split_once(" - ") {
        Some((home, away)) => (Some(home), Some(away)),
        None => (None, None),
    };
    let text = |part: &str| Some(part.trim().to_string()).filter(|part| !part.is_empty());
    (
        home.and_then(text),
        away.and_then(text),
        series.and_then(text),
    )
}

/// The two sides of a title of the form `A - B`, which may name a game.
pub(crate) fn two_sides(title: &str) -> Option<(String, String)> {
    let (left, right) = title.split_once(" - ")?;
    let (left, right) = (left.trim(), right.trim());
    let both = !left.is_empty() && !right.is_empty();
    both.then(|| (left.to_string(), right.to_string()))
}

/// Parts a text that ends with `(...)` from what the last pair holds, which
/// may have pairs of its own.
fn last_in_parentheses(text: &str) -> (&str, Option<&str>) {
    if !text.ends_with(')') {
        return (text, None);
    }
    let mut depth = 0;
    for (at, c) in text.char_indices().rev() {
        match c {
            ')' => depth += 1,
            '(' => depth -= 1,
            _ => {}
        }
        if depth == 0 {
            return (text[..at].trim_end(), Some(&text[at + 1..text.len() - 1]));
        }
    }
    (text, None)
}

/// The time of `Samling: kl HH:MM` in the first line of a description, also
/// when a place is named before it: `Samling: North Hall, Town, kl HH:MM`. The
/// lines after it are free text.
fn gathering(description: &str) -> Option<NaiveTime> {
    let line = description.lines().next()?.to_lowercase();
    let (_, rest) = line.split_once("samling:")?;
    rest.split(',').find_map(|part| {
        let time: String = part
            .trim_start()
            .strip_prefix("kl")?
            .trim_start()
            .chars()
            .take_while(|c| c.is_ascii_digit() || *c == ':')
            .collect();
        NaiveTime::parse_from_str(time.trim_end_matches(':'), "%H:%M").ok()
    })
}

/// A start or end as a time in `timezone`; a date is its midnight.
fn instant(when: When, timezone: Tz) -> Option<DateTime<Tz>> {
    match when {
        When::Date(date) => local(date.and_time(NaiveTime::MIN), timezone),
        When::Utc(time) => Some(timezone.from_utc_datetime(&time)),
        When::Local(time) => local(time, timezone),
    }
}

/// A local time: the first of the two when the clock is turned back over it,
/// an hour later when the clock is turned forward past it.
pub(crate) fn local(time: NaiveDateTime, timezone: Tz) -> Option<DateTime<Tz>> {
    let read = |time| timezone.from_local_datetime(&time).earliest();
    read(time).or_else(|| read(time.checked_add_signed(TimeDelta::hours(1))?))
}

#[cfg(test)]
mod tests {
    use chrono::{DateTime, NaiveDate, Utc};

    use crate::source::{Event, Feed, Kind, Reason, Source, Status, Svenskalag};

    const FIXTURE: &[u8] = include_bytes!("../tests/fixtures/club.ics");

    fn day(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).unwrap()
    }

    /// The events of `feed` as seen at noon on `today`.
    fn read(feed: &[u8], today: NaiveDate) -> Feed {
        let source = Source::Svenskalag(Svenskalag {
            url: "https://calendar.example/feed.ics?key=private-key".into(),
            team_suffix: "Example Club".into(),
            cup_words: vec!["Cup".into(), "träffen".into()],
            practice_words: crate::source::default_practice_words(),
        });
        let now: DateTime<Utc> = today.and_hms_opt(12, 0, 0).unwrap().and_utc();
        source
            .events(feed, now, chrono_tz::Europe::Stockholm)
            .expect("the feed is read")
    }

    fn autumn(today: NaiveDate) -> Feed {
        read(FIXTURE, today)
    }

    fn event(uid: &str) -> Event {
        let events = autumn(day(2098, 8, 1)).events;
        let found = events.into_iter().find(|event| event.source_ref == uid);
        found.expect("the event is read")
    }

    fn refs(feed: &Feed) -> Vec<&str> {
        let refs = feed.events.iter().map(|event| event.source_ref.as_str());
        refs.map(|uid| uid.trim_end_matches("@calendar.example"))
            .collect()
    }

    /// One event of a calendar, with these lines besides its uid.
    fn one(lines: &str) -> Feed {
        let feed =
            format!("BEGIN:VCALENDAR\nBEGIN:VEVENT\nUID:a\n{lines}\nEND:VEVENT\nEND:VCALENDAR\n");
        read(feed.as_bytes(), day(2027, 1, 1))
    }

    fn times(event: &Event) -> [String; 3] {
        [event.starts_at, event.ends_at, event.gathers_at].map(|time| time.to_rfc3339())
    }

    #[test]
    fn the_kind_is_a_cup_word_then_match_then_a_practice_word_then_event() {
        let kind = |title: &str| {
            one(&format!("SUMMARY:{title} // F11\nDTSTART:20270501T100000")).events[0].kind
        };
        assert_eq!(
            [
                "Match: A - B (Summer CUP)",
                "Match: A - B",
                "Träningsmatch",
                "Ingen träning v. 8",
                "TRÄNING",
                "Parents' meeting",
            ]
            .map(kind),
            [
                Kind::Cup,
                Kind::Match,
                Kind::Practice,
                Kind::Practice,
                Kind::Practice,
                Kind::Event
            ]
        );
    }

    #[test]
    fn an_event_whose_team_is_empty_after_the_suffix_is_a_club_event() {
        let team = |title: &str, suffix: &str| {
            let source = Source::Svenskalag(Svenskalag {
                url: "https://calendar.example/feed.ics".into(),
                team_suffix: suffix.into(),
                cup_words: Vec::new(),
                practice_words: Vec::new(),
            });
            let feed = format!(
                "BEGIN:VCALENDAR\nBEGIN:VEVENT\nUID:a\nSUMMARY:{title}\n\
                 DTSTART:20270501T100000\nEND:VEVENT\nEND:VCALENDAR\n"
            );
            let now = day(2027, 1, 1).and_hms_opt(12, 0, 0).unwrap().and_utc();
            let event = source
                .events(feed.as_bytes(), now, chrono_tz::Europe::Stockholm)
                .unwrap()
                .events
                .remove(0);
            (event.title, event.team)
        };
        let club = ("Open court".to_string(), String::new());
        assert_eq!(
            [
                team("Open court // Example Club", "Example Club"),
                team("Open court // Example Club", "- Example Club"),
                team("Open court // - Example Club", "Example Club"),
                team("Open court", "Example Club"),
                team("Open court // P12 - Example Club", "- Example Club"),
            ],
            [
                club.clone(),
                club.clone(),
                club.clone(),
                club,
                ("Open court".to_string(), "P12".to_string())
            ]
        );
    }

    #[test]
    fn a_recurring_event_is_skipped_and_said() {
        let feed =
            one("SUMMARY:Practice // F11\nDTSTART:20260101T100000\nRRULE:FREQ=WEEKLY;COUNT=200");
        let skipped: Vec<_> = feed
            .skipped
            .iter()
            .map(|skipped| (skipped.title.as_str(), skipped.reason))
            .collect();
        assert_eq!(
            (feed.events.len(), skipped),
            (0, vec![("Practice // F11", Reason::Recurring)])
        );
    }

    #[test]
    fn the_description_is_kept_without_the_footer_and_without_links() {
        let feed = one("SUMMARY:Match // F11\nDTSTART:20270501T100000\n\
             DESCRIPTION:Samling: kl 09:15\\n\\nBring both shirts\\, see \
             https://calendar.example/?key=private-key or www.example.org\\n\\n---\\n\
             Sent from https://www.svenskalag.se/example\\nMore about the club app");
        assert_eq!(
            feed.events[0].description,
            "Samling: kl 09:15\n\nBring both shirts, see or"
        );
    }

    #[test]
    fn the_title_gives_the_team_without_the_suffix_and_home_away_and_series() {
        let event = event("match-1@calendar.example");
        assert_eq!(
            (
                event.team.as_str(),
                event.title.as_str(),
                event.home.as_deref(),
                event.away.as_deref(),
                event.series.as_deref(),
                event.venue.as_str(),
            ),
            (
                "P12",
                "Match: Example Club - Visiting Club (Autumn series)",
                Some("Example Club"),
                Some("Visiting Club"),
                Some("Autumn series"),
                "Example Field, pitch 2",
            )
        );
    }

    #[test]
    fn only_a_cancelled_status_gives_cancelled() {
        assert_eq!(
            (
                event("match-1@calendar.example").status,
                event("match-2@calendar.example").status
            ),
            (Status::Scheduled, Status::Cancelled)
        );
    }

    #[test]
    fn gathering_is_the_time_of_the_description_or_the_start() {
        assert_eq!(
            (
                times(&event("match-1@calendar.example")),
                times(&event("match-2@calendar.example")),
                times(&event("match-3@calendar.example"))[2].clone()
            ),
            (
                [
                    "2098-08-16T10:00:00+02:00".into(),
                    "2098-08-16T11:30:00+02:00".into(),
                    "2098-08-16T09:15:00+02:00".into()
                ],
                [
                    // Written in UTC
                    "2098-08-17T14:00:00+02:00".into(),
                    "2098-08-17T15:00:00+02:00".into(),
                    "2098-08-17T14:00:00+02:00".into()
                ],
                "2098-11-02T17:45:00+01:00".into()
            )
        );
    }

    #[test]
    fn only_the_first_line_of_the_description_gives_the_gathering_time() {
        let gathers = |description| {
            let feed = one(&format!(
                "SUMMARY:Match // F11\nDTSTART:20270501T100000\nDESCRIPTION:{description}"
            ));
            feed.events[0].gathers_at.to_rfc3339()
        };
        let start = "2027-05-01T10:00:00+02:00";
        assert_eq!(
            (
                gathers("Samling: North Hall\\nThe other team\\, kl 07:00"),
                gathers("Shirts: white\\nSamling: kl 07:00")
            ),
            (start.into(), start.into())
        );
    }

    #[test]
    fn a_missing_end_is_an_hour_later_or_a_day_for_an_all_day_event() {
        let ends = |uid| {
            let event = event(uid);
            (event.all_day, event.ends_at.to_rfc3339())
        };
        assert_eq!(
            (
                ends("cup-1@calendar.example"),
                ends("cup-2@calendar.example"),
                ends("match-3@calendar.example")
            ),
            (
                (true, "2098-08-25T00:00:00+02:00".into()),
                (true, "2098-09-07T00:00:00+02:00".into()),
                (false, "2098-11-02T19:30:00+01:00".into())
            )
        );
    }

    #[test]
    fn a_local_time_that_a_clock_change_skips_or_repeats_is_still_read() {
        let start = |time| {
            let feed = one(&format!("SUMMARY:Match // F11\nDTSTART:{time}"));
            feed.events[0].starts_at.to_rfc3339()
        };
        assert_eq!(
            (start("20270328T023000"), start("20271031T023000")),
            (
                "2027-03-28T03:30:00+02:00".into(),
                "2027-10-31T02:30:00+02:00".into()
            )
        );
    }

    #[test]
    fn the_window_is_from_thirty_days_back_with_no_end() {
        let feed = autumn(day(2098, 9, 17));
        assert_eq!(
            (feed.from, refs(&feed), feed.outside_window),
            (
                day(2098, 8, 18),
                vec![
                    "training-1",
                    "cup-1",
                    "cup-2",
                    "match-4",
                    "match-3",
                    "match-5"
                ],
                2
            )
        );
    }

    #[test]
    fn an_event_without_a_start_or_a_uid_or_with_a_uid_again_is_skipped() {
        let feed = b"BEGIN:VCALENDAR\n\
            BEGIN:VEVENT\nUID:a\nSUMMARY:Match // F11\nEND:VEVENT\n\
            BEGIN:VEVENT\nSUMMARY:Match // F11\nDTSTART:20270501T100000\nEND:VEVENT\n\
            BEGIN:VEVENT\nUID:b\nSUMMARY:Match // F11\nDTSTART:20270501T100000\nEND:VEVENT\n\
            BEGIN:VEVENT\nUID:b\nSUMMARY:Match // F11\nDTSTART:20270508T100000\nEND:VEVENT\n\
            END:VCALENDAR\n";
        let feed = read(feed, day(2027, 1, 1));
        let reasons: Vec<Reason> = feed.skipped.iter().map(|skipped| skipped.reason).collect();
        assert_eq!(
            (feed.events.len(), reasons),
            (1, vec![Reason::NoStart, Reason::NoUid, Reason::SameUid])
        );
    }

    #[test]
    fn links_and_control_characters_are_left_out_of_the_texts() {
        let feed = one(
            "SUMMARY:Match: A - B webcal://calendar.example/?key=private-key // F11\u{1b}\n\
             LOCATION:Field\\nhttps://calendar.example/?key=private-key\n\
             DTSTART:20270501T100000",
        );
        let event = &feed.events[0];
        assert_eq!(
            (
                event.title.as_str(),
                event.venue.as_str(),
                event.team.as_str()
            ),
            ("Match: A - B", "Field", "F11")
        );
    }
}
