//! Calendar text (iCalendar, RFC 5545) to events. It reads only what the calendar
//! is made of and knows nothing of any source's rules.

use chrono::{NaiveDate, NaiveDateTime};

/// One event, with its texts unescaped and empty when left out.
#[derive(Debug, Default, PartialEq)]
pub struct Event {
    pub uid: String,
    pub title: String,
    pub description: String,
    pub location: String,
    pub status: String,
    /// None when left out or unreadable.
    pub start: Option<When>,
    pub end: Option<When>,
    /// The event repeats: it has an `RRULE`, which is not read further.
    pub recurring: bool,
}

/// A start or end as written. A timezone named on the value is not kept.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum When {
    /// `VALUE=DATE`: all day.
    Date(NaiveDate),
    /// A time ending in `Z`.
    Utc(NaiveDateTime),
    /// Any other time: of the timezone the reader chooses.
    Local(NaiveDateTime),
}

/// Why a text gives no events.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unreadable {
    /// Not a calendar, or one that is cut off.
    NotACalendar,
    NotUtf8,
}

/// The events of a calendar, in its order.
pub fn parse(feed: &[u8]) -> Result<Vec<Event>, Unreadable> {
    let feed = feed.strip_prefix(b"\xef\xbb\xbf").unwrap_or(feed);
    let mut events = Vec::new();
    // The components that are open, the innermost last
    let mut open: Vec<String> = Vec::new();
    let mut calendar = false;
    for line in unfold(feed) {
        if !calendar && !line.eq_ignore_ascii_case(b"BEGIN:VCALENDAR") {
            return Err(Unreadable::NotACalendar);
        }
        calendar = true;
        let line = String::from_utf8(line).map_err(|_| Unreadable::NotUtf8)?;
        let Some(property) = Property::of(&line) else {
            continue;
        };
        match property.name.as_str() {
            "BEGIN" => {
                let component = property.value.to_ascii_uppercase();
                if component == "VEVENT" {
                    events.push(Event::default());
                }
                open.push(component);
            }
            "END" => {
                if !open
                    .pop()
                    .is_some_and(|c| c.eq_ignore_ascii_case(property.value))
                {
                    return Err(Unreadable::NotACalendar);
                }
            }
            _ if open.last().is_some_and(|c| c == "VEVENT") => {
                if let Some(event) = events.last_mut() {
                    event.read(&property);
                }
            }
            _ => {}
        }
    }
    if !calendar || !open.is_empty() {
        return Err(Unreadable::NotACalendar);
    }
    Ok(events)
}

/// The lines, those folded over several put together again. It is done on
/// bytes: a fold can part the bytes of one character.
fn unfold(feed: &[u8]) -> Vec<Vec<u8>> {
    let mut lines: Vec<Vec<u8>> = Vec::new();
    for line in feed.split(|byte| *byte == b'\n') {
        let line = line.strip_suffix(b"\r").unwrap_or(line);
        match (line.first(), lines.last_mut()) {
            (Some(b' ' | b'\t'), Some(last)) => last.extend_from_slice(&line[1..]),
            (None, _) => {}
            _ => lines.push(line.to_vec()),
        }
    }
    lines
}

/// `NAME;PARAMETER=x:value`
struct Property<'a> {
    name: String,
    parameters: &'a str,
    value: &'a str,
}

impl<'a> Property<'a> {
    fn of(line: &'a str) -> Option<Self> {
        // The value starts at the first colon outside quotes
        let mut quoted = false;
        let colon = line.find(|c| {
            quoted ^= c == '"';
            c == ':' && !quoted
        })?;
        let (head, value) = (&line[..colon], &line[colon + 1..]);
        let (name, parameters) = head.split_once(';').unwrap_or((head, ""));
        Some(Property {
            name: name.to_ascii_uppercase(),
            parameters,
            value,
        })
    }

    fn when(&self) -> Option<When> {
        let value = self.value.trim();
        let all_day = self
            .parameters
            .split(';')
            .any(|parameter| parameter.eq_ignore_ascii_case("VALUE=DATE"));
        if all_day {
            let date = NaiveDate::parse_from_str(value, "%Y%m%d").ok();
            return date.filter(|_| value.len() == 8).map(When::Date);
        }
        let time = |text| NaiveDateTime::parse_from_str(text, "%Y%m%dT%H%M%S").ok();
        match value.strip_suffix(['Z', 'z']) {
            Some(utc) => time(utc).map(When::Utc),
            None => time(value).map(When::Local),
        }
    }
}

impl Event {
    fn read(&mut self, property: &Property) {
        match property.name.as_str() {
            "UID" => self.uid = property.value.trim().to_string(),
            "SUMMARY" => self.title = unescape(property.value),
            "DESCRIPTION" => self.description = unescape(property.value),
            "LOCATION" => self.location = unescape(property.value),
            "STATUS" => self.status = property.value.trim().to_string(),
            "DTSTART" => self.start = property.when(),
            "DTEND" => self.end = property.when(),
            "RRULE" => self.recurring = true,
            _ => {}
        }
    }
}

/// `\n` is a new line; any other escaped character is itself.
fn unescape(value: &str) -> String {
    let mut text = String::with_capacity(value.len());
    let mut characters = value.chars();
    while let Some(c) = characters.next() {
        match c {
            '\\' => match characters.next() {
                Some('n' | 'N') => text.push('\n'),
                Some(other) => text.push(other),
                None => text.push('\\'),
            },
            c => text.push(c),
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURE: &[u8] = include_bytes!("../tests/fixtures/club.ics");

    fn day(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).unwrap()
    }

    fn event(uid: &str) -> Event {
        let events = parse(FIXTURE).expect("the fixture is a calendar");
        let found = events.into_iter().find(|event| event.uid == uid);
        found.expect("the fixture has the event")
    }

    #[test]
    fn folded_lines_are_joined_and_escaped_characters_read() {
        let event = event("match-1@calendar.example");
        assert_eq!(
            (
                event.title.as_str(),
                event.location.as_str(),
                event.description.as_str()
            ),
            (
                "Match: Example Club - Visiting Club (Autumn series) // P12 Example Club",
                "Example Field, pitch 2",
                "Samling: kl 09:15\nShirts; white, socks: blue\nPath C:\\club"
            )
        );
    }

    #[test]
    fn times_are_read_as_written_local_utc_or_a_date() {
        let times = |uid| {
            let event = event(uid);
            (event.start, event.end)
        };
        let at = |d, h, min| day(2098, 8, d).and_hms_opt(h, min, 0).unwrap();
        assert_eq!(
            (
                times("match-1@calendar.example"),
                times("match-2@calendar.example"),
                times("cup-1@calendar.example")
            ),
            (
                (
                    Some(When::Local(at(16, 10, 0))),
                    Some(When::Local(at(16, 11, 30)))
                ),
                (
                    Some(When::Utc(at(17, 12, 0))),
                    Some(When::Utc(at(17, 13, 0)))
                ),
                (
                    Some(When::Date(day(2098, 8, 23))),
                    Some(When::Date(day(2098, 8, 25)))
                )
            )
        );
    }

    #[test]
    fn a_part_of_an_event_such_as_an_alarm_does_not_replace_its_fields() {
        assert_eq!(event("match-2@calendar.example").description, "");
    }

    #[test]
    fn line_endings_and_a_byte_order_mark_do_not_matter() {
        let text = std::str::from_utf8(FIXTURE).unwrap();
        let windows = format!("\u{feff}{}", text.replace('\n', "\r\n"));
        assert_eq!(parse(windows.as_bytes()), parse(FIXTURE));
    }

    #[test]
    fn a_character_folded_in_two_is_read() {
        let mut feed = b"BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nSUMMARY:H\xc3\r\n \xb6st\r\n".to_vec();
        feed.extend_from_slice(b"END:VEVENT\r\nEND:VCALENDAR\r\n");
        assert_eq!(parse(&feed).unwrap()[0].title, "H\u{f6}st");
    }

    #[test]
    fn what_is_missing_or_unreadable_is_left_empty() {
        let feed = "BEGIN:VCALENDAR\nBEGIN:VEVENT\nDTSTART:tomorrow\nDTEND;VALUE=DATE:2098\n\
                    a line of nothing\nEND:VEVENT\nEND:VCALENDAR\n";
        let events = parse(feed.as_bytes()).unwrap();
        assert_eq!(
            (events[0].uid.as_str(), &events[0].start, &events[0].end),
            ("", &None, &None)
        );
    }

    #[test]
    fn what_is_not_a_whole_calendar_of_utf_8_is_refused() {
        let refused = |feed: &[u8]| parse(feed).err();
        let cut = &FIXTURE[..FIXTURE.len() / 2];
        assert_eq!(
            (
                refused(b""),
                refused(b"<html>Log in</html>"),
                refused(b"BEGIN:VCALENDAR\nBEGIN:VEVENT\nEND:VEVENT\n"),
                refused(b"BEGIN:VCALENDAR\nEND:VEVENT\nEND:VCALENDAR\n"),
                refused(cut).is_some(),
                refused(b"BEGIN:VCALENDAR\nX:\xff\nEND:VCALENDAR\n"),
            ),
            (
                Some(Unreadable::NotACalendar),
                Some(Unreadable::NotACalendar),
                Some(Unreadable::NotACalendar),
                Some(Unreadable::NotACalendar),
                true,
                Some(Unreadable::NotUtf8),
            )
        );
    }
}
