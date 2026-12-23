//! Which events of a Svenskalag calendar are games, and what each says.

use std::collections::{BTreeMap, HashSet};

use chrono::{DateTime, NaiveDate, NaiveDateTime, NaiveTime, TimeDelta, TimeZone};
use chrono_tz::Tz;

use crate::ical::{Event, When};
use crate::source::{Game, Games, Kind, Reason, Skipped, Status, Svenskalag, Unrecognised};

/// The games among the events, those on the days from `from` to `to`.
pub fn games(
    events: &[Event],
    settings: &Svenskalag,
    timezone: Tz,
    (from, to): (NaiveDate, NaiveDate),
) -> Games {
    let mut found = Games {
        from,
        to,
        games: Vec::new(),
        skipped: Vec::new(),
        other_events: 0,
        unrecognised: Vec::new(),
        outside_window: 0,
    };
    let mut seen = HashSet::new();
    let mut unrecognised = BTreeMap::new();
    for event in events {
        let title = plain(&event.title);
        let kind = kind(&title, &settings.cup_words);
        let start = event.start.and_then(|start| instant(start, timezone));
        let date = start.map(|start| start.date_naive());
        // An event without a date stays, so that it is said and not lost
        if date.is_some_and(|date| date < from || date > to) {
            found.outside_window += usize::from(kind.is_some());
            continue;
        }
        let Some(kind) = kind else {
            found.other_events += 1;
            *unrecognised.entry(title).or_insert(0) += 1;
            continue;
        };
        let mut skip = |reason| {
            found.skipped.push(Skipped {
                source_ref: event.uid.clone(),
                title: title.clone(),
                date,
                reason,
            })
        };
        let (Some(start), Some(date)) = (start, date) else {
            skip(Reason::NoStart);
            continue;
        };
        if event.uid.is_empty() {
            skip(Reason::NoUid);
            continue;
        }
        let Some((before, team)) = team(&title, &settings.team_suffix) else {
            skip(Reason::NoTeam);
            continue;
        };
        if !seen.insert(&event.uid) {
            skip(Reason::SameUid);
            continue;
        }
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
        let (home, away, series) = sides(before);
        found.games.push(Game {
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
            title: before.to_string(),
            starts_at: start,
            ends_at,
            all_day,
            gathers_at,
            venue: plain(&event.location),
        });
    }
    found.games.sort_by_key(|game| game.starts_at);
    found.unrecognised = unrecognised
        .into_iter()
        .map(|(title, count)| Unrecognised { title, count })
        .collect();
    found
}

/// A text of the feed on one line, without control characters and without
/// links: the feed's own address carries a key.
fn plain(text: &str) -> String {
    let words = text.split_whitespace().filter(|word| !word.contains("://"));
    let text = words.collect::<Vec<_>>().join(" ");
    text.chars().filter(|c| !c.is_control()).collect()
}

/// What a game the title says it is; none when it says no game. A cup word
/// counts before `Match`: it is there to mark the cup games.
fn kind(title: &str, cup_words: &[String]) -> Option<Kind> {
    let lower = title.to_lowercase();
    if cup_words
        .iter()
        .any(|word| lower.contains(&word.to_lowercase()))
    {
        return Some(Kind::Cup);
    }
    title.starts_with("Match").then_some(Kind::Match)
}

/// The text before the last `//`, and the team after it.
fn team<'a>(title: &'a str, suffix: &str) -> Option<(&'a str, &'a str)> {
    let (before, team) = title.rsplit_once("//")?;
    let team = team.trim();
    let team = match team.strip_suffix(suffix).filter(|_| !suffix.is_empty()) {
        // What joins the suffix to the name may have been left out of it
        Some(name) => name.trim().trim_end_matches('-').trim_end(),
        None => team,
    };
    (!team.is_empty()).then_some((before.trim(), team))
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
fn local(time: NaiveDateTime, timezone: Tz) -> Option<DateTime<Tz>> {
    let read = |time| timezone.from_local_datetime(&time).earliest();
    read(time).or_else(|| read(time.checked_add_signed(TimeDelta::hours(1))?))
}

#[cfg(test)]
mod tests {
    use chrono::{DateTime, NaiveDate, Utc};

    use crate::source::{Game, Games, Kind, Reason, Source, Status, Svenskalag};

    const FIXTURE: &[u8] = include_bytes!("../tests/fixtures/example-club.ics");

    fn day(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).unwrap()
    }

    /// The games of `feed` for a season from `starts_on` to `ends_on`, as
    /// seen at noon on `today`.
    fn read(feed: &[u8], (starts_on, ends_on): (NaiveDate, NaiveDate), today: NaiveDate) -> Games {
        let source = Source::Svenskalag(Svenskalag {
            url: "https://calendar.example/feed.ics?key=private-key".into(),
            team_suffix: "Example Club".into(),
            cup_words: vec!["Cup".into(), "träffen".into()],
            timezone: "Europe/Stockholm".into(),
        });
        let now: DateTime<Utc> = today.and_hms_opt(12, 0, 0).unwrap().and_utc();
        source
            .games(feed, (starts_on, ends_on), now)
            .expect("the feed is read")
    }

    fn autumn(today: NaiveDate) -> Games {
        read(FIXTURE, (day(2098, 7, 1), day(2098, 12, 31)), today)
    }

    fn game(uid: &str) -> Game {
        let games = autumn(day(2098, 8, 1)).games;
        let found = games.into_iter().find(|game| game.source_ref == uid);
        found.expect("the event is a game")
    }

    fn refs(games: &Games) -> Vec<&str> {
        let refs = games.games.iter().map(|game| game.source_ref.as_str());
        refs.map(|uid| uid.trim_end_matches("@calendar.example"))
            .collect()
    }

    /// One event of a calendar, with these lines besides its uid.
    fn one(lines: &str) -> Games {
        let feed =
            format!("BEGIN:VCALENDAR\nBEGIN:VEVENT\nUID:a\n{lines}\nEND:VEVENT\nEND:VCALENDAR\n");
        let year = (day(2027, 1, 1), day(2027, 12, 31));
        read(feed.as_bytes(), year, day(2027, 1, 1))
    }

    fn times(game: &Game) -> [String; 3] {
        [game.starts_at, game.ends_at, game.gathers_at].map(|time| time.to_rfc3339())
    }

    #[test]
    fn matches_and_cups_are_games_and_other_events_are_not() {
        let games = autumn(day(2098, 8, 1));
        let kinds: Vec<Kind> = games.games.iter().map(|game| game.kind).collect();
        assert_eq!(
            (refs(&games), kinds, games.other_events),
            (
                vec!["match-1", "match-2", "cup-1", "cup-2", "match-3"],
                vec![Kind::Match, Kind::Match, Kind::Cup, Kind::Cup, Kind::Match],
                1
            )
        );
    }

    #[test]
    fn a_match_with_a_cup_word_is_a_cup_game_that_keeps_its_teams() {
        let games = one("SUMMARY:Match: A - B (Summer CUP) // F11\nDTSTART:20270501T100000").games;
        assert_eq!(
            (
                games[0].kind,
                games[0].home.as_deref(),
                games[0].away.as_deref()
            ),
            (Kind::Cup, Some("A"), Some("B"))
        );
    }

    #[test]
    fn the_title_gives_the_team_without_the_suffix_and_home_away_and_series() {
        let game = game("match-1@calendar.example");
        assert_eq!(
            (
                game.team.as_str(),
                game.title.as_str(),
                game.home.as_deref(),
                game.away.as_deref(),
                game.series.as_deref(),
                game.venue.as_str(),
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
    fn an_event_without_a_team_is_skipped_and_said() {
        let games = autumn(day(2098, 8, 1));
        let skipped: Vec<_> = games
            .skipped
            .iter()
            .map(|skipped| (skipped.title.as_str(), skipped.date, skipped.reason))
            .collect();
        assert_eq!(
            skipped,
            [(
                "Match: Example Club - Southern Club (Autumn series)",
                Some(day(2098, 9, 13)),
                Reason::NoTeam
            )]
        );
    }

    #[test]
    fn only_a_cancelled_status_gives_cancelled() {
        assert_eq!(
            (
                game("match-1@calendar.example").status,
                game("match-2@calendar.example").status
            ),
            (Status::Scheduled, Status::Cancelled)
        );
    }

    #[test]
    fn gathering_is_the_time_of_the_description_or_the_start() {
        assert_eq!(
            (
                times(&game("match-1@calendar.example")),
                times(&game("match-2@calendar.example"))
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
                ]
            )
        );
    }

    #[test]
    fn a_gathering_place_before_the_time_may_be_named_commas_and_all() {
        let game = game("match-3@calendar.example");
        assert_eq!(game.gathers_at.to_rfc3339(), "2098-11-02T17:45:00+01:00");
    }

    #[test]
    fn only_the_first_line_of_the_description_gives_the_gathering_time() {
        let gathers = |description| {
            let games = one(&format!(
                "SUMMARY:Match // F11\nDTSTART:20270501T100000\nDESCRIPTION:{description}"
            ));
            games.games[0].gathers_at.to_rfc3339()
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
            let game = game(uid);
            (game.all_day, game.ends_at.to_rfc3339())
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
            let games = one(&format!("SUMMARY:Match // F11\nDTSTART:{time}")).games;
            games[0].starts_at.to_rfc3339()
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
    fn the_window_is_from_thirty_days_back_or_the_season_start_to_its_end() {
        let early = autumn(day(2098, 7, 1));
        let late = autumn(day(2098, 9, 17));
        assert_eq!(
            (
                (early.from, early.to, early.outside_window),
                (late.from, refs(&late), late.outside_window)
            ),
            (
                (day(2098, 7, 1), day(2098, 12, 31), 1),
                (day(2098, 8, 18), vec!["cup-1", "cup-2", "match-3"], 3)
            )
        );
    }

    #[test]
    fn an_unrecognised_event_is_listed_only_in_the_window_or_without_a_start() {
        let event = |title, lines| format!("BEGIN:VEVENT\nSUMMARY:{title}\n{lines}END:VEVENT\n");
        let feed = [
            "BEGIN:VCALENDAR\n".to_string(),
            event("Before", "DTSTART:20261231T180000\n"),
            event("First day", "DTSTART:20270101T000000\n"),
            event("Last day", "DTSTART:20271231T235900\n"),
            event("After", "DTSTART:20280101T000000\n"),
            event("No start", ""),
            "END:VCALENDAR\n".to_string(),
        ]
        .concat();
        let year = (day(2027, 1, 1), day(2027, 12, 31));
        let games = read(feed.as_bytes(), year, day(2027, 1, 1));
        let titles: Vec<&str> = games
            .unrecognised
            .iter()
            .map(|other| other.title.as_str())
            .collect();
        assert_eq!(
            (titles, games.other_events, games.outside_window),
            (vec!["First day", "Last day", "No start"], 3, 0)
        );
    }

    #[test]
    fn a_game_without_a_start_or_a_uid_or_with_a_uid_again_is_skipped() {
        let feed = b"BEGIN:VCALENDAR\n\
            BEGIN:VEVENT\nUID:a\nSUMMARY:Match // F11\nEND:VEVENT\n\
            BEGIN:VEVENT\nSUMMARY:Match // F11\nDTSTART:20270501T100000\nEND:VEVENT\n\
            BEGIN:VEVENT\nUID:b\nSUMMARY:Match // F11\nDTSTART:20270501T100000\nEND:VEVENT\n\
            BEGIN:VEVENT\nUID:b\nSUMMARY:Match // F11\nDTSTART:20270508T100000\nEND:VEVENT\n\
            END:VCALENDAR\n";
        let games = read(feed, (day(2027, 1, 1), day(2027, 12, 31)), day(2027, 1, 1));
        let reasons: Vec<Reason> = games.skipped.iter().map(|skipped| skipped.reason).collect();
        assert_eq!(
            (games.games.len(), reasons),
            (1, vec![Reason::NoStart, Reason::NoUid, Reason::SameUid])
        );
    }

    #[test]
    fn links_and_control_characters_are_left_out_of_the_texts() {
        let games = one(
            "SUMMARY:Match: A - B webcal://calendar.example/?key=private-key // F11\u{1b}\n\
             LOCATION:Field\\nhttps://calendar.example/?key=private-key\n\
             DTSTART:20270501T100000",
        );
        let game = &games.games[0];
        assert_eq!(
            (game.title.as_str(), game.venue.as_str(), game.team.as_str()),
            ("Match: A - B", "Field", "F11")
        );
    }

    #[test]
    fn a_suffix_entered_without_its_hyphen_leaves_none_on_the_team() {
        let team = |title| super::team(title, "Example Club").map(|(_, team)| team);
        assert_eq!(
            (
                team("Match // Boys 2013 - Example Club"),
                team("Match // Girls 2012-2013 Example Club"),
                team("Match // - Example Club"),
            ),
            (Some("Boys 2013"), Some("Girls 2012-2013"), None)
        );
    }
}
