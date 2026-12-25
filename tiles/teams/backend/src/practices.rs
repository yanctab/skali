//! A weekly practice from a line of a team's introduction. Pure.

use skali_module_api::serde::{Serialize, Serializer};

use crate::contacts::{self, Times};

/// What a line says about practising.
#[derive(Debug, PartialEq, Eq)]
pub enum Line {
    Practice(Practice),
    /// It starts with a weekday and cannot be read.
    Unread,
    Neither,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Practice {
    /// 1 is Monday, 7 is Sunday.
    #[serde(serialize_with = "english")]
    pub weekday: u8,
    pub starts_at: String,
    pub ends_at: String,
    /// The hall; empty when the line names none.
    pub venue: String,
    /// What stands in parentheses.
    pub note: String,
}

/// The weekdays in English, as output names them.
const DAYS: [&str; 7] = [
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
    "Sunday",
];

/// The English name of the weekday with this number.
pub fn day_name(weekday: u8) -> &'static str {
    let index = usize::from(weekday).wrapping_sub(1);
    DAYS.get(index).copied().unwrap_or_default()
}

fn english<S: Serializer>(weekday: &u8, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.serialize_str(&day_name(*weekday).to_lowercase())
}

pub fn read(line: &str) -> Line {
    let Some((day, rest)) = weekday(line) else {
        return Line::Neither;
    };
    match practice(day, rest) {
        Some(practice) => Line::Practice(practice),
        None => Line::Unread,
    }
}

const WEEKDAYS: [&str; 7] = [
    "måndag", "tisdag", "onsdag", "torsdag", "fredag", "lördag", "söndag",
];

/// The number of the weekday that `word` is, singular or plural.
fn day_named(word: &str) -> Option<u8> {
    let word = word.to_lowercase();
    let day = word.strip_suffix("ar").unwrap_or(&word);
    (1..)
        .zip(WEEKDAYS)
        .find_map(|(number, name)| (name == day).then_some(number))
}

/// The weekday that the line starts with, and what follows it.
fn weekday(line: &str) -> Option<(u8, &str)> {
    let line = line.trim_start();
    let end = line
        .find(|c: char| !c.is_alphabetic())
        .unwrap_or(line.len());
    let (word, rest) = line.split_at(end);
    Some((day_named(word)?, rest))
}

/// Whether the line starts with a weekday, singular or plural.
pub fn starts_with_weekday(line: &str) -> bool {
    weekday(line).is_some()
}

/// Whether the line starts with a weekday and has a time range, readable as a
/// practice or not: such a line ends a list of coaches.
pub fn has_time_range(line: &str) -> bool {
    starts_with_weekday(line) && !time_ranges(line).is_empty()
}

/// A time of day as written, and where it stands in its line.
struct Time {
    hour: u32,
    minute: u32,
    end: usize,
}

/// The time that starts at `at`: `17.00` or `9:00`.
fn time(line: &str, at: usize) -> Option<Time> {
    let text = &line.as_bytes()[at..];
    let digits = |from: usize| {
        text[from..]
            .iter()
            .take_while(|b| b.is_ascii_digit())
            .count()
    };
    let hour = digits(0);
    if !(1..=2).contains(&hour) || !matches!(text.get(hour), Some(b'.' | b':')) {
        return None;
    }
    if digits(hour + 1) != 2 {
        return None;
    }
    let end = hour + 3;
    Some(Time {
        hour: line[at..at + hour].parse().ok()?,
        minute: line[at + hour + 1..at + end].parse().ok()?,
        end: at + end,
    })
}

/// A time range and the bytes of the line that it takes up.
struct Range {
    start: usize,
    from: Time,
    to: Time,
}

/// The time ranges of a line: two times with a dash between them.
fn time_ranges(line: &str) -> Vec<Range> {
    let number_before = |at: usize| {
        let mut back = line[..at].chars().rev();
        match back.next() {
            Some('.' | ':') => back.next().is_some_and(|c| c.is_ascii_digit()),
            other => other.is_some_and(|c| c.is_ascii_digit()),
        }
    };
    let number_after = |at: usize| {
        let mut next = line[at..].chars();
        match next.next() {
            Some('.' | ':') => next.next().is_some_and(|c| c.is_ascii_digit()),
            other => other.is_some_and(|c| c.is_ascii_digit()),
        }
    };
    let range = |start: usize| {
        if number_before(start) {
            return None;
        }
        let from = time(line, start)?;
        let dash = line[from.end..].trim_start();
        let second = dash
            .strip_prefix(['-', '‐', '‑', '‒', '–', '—', '−'])?
            .trim_start();
        let to = time(line, line.len() - second.len())?;
        (!number_after(to.end)).then_some(Range { start, from, to })
    };
    let mut found: Vec<Range> = Vec::new();
    for (at, _) in line.match_indices(|c: char| c.is_ascii_digit()) {
        if found.last().is_none_or(|last| at >= last.to.end) {
            found.extend(range(at));
        }
    }
    found
}

/// The practice on a `day`, from what the line has after its weekday: one time
/// range, the hall before or after it, and a note in parentheses.
fn practice(weekday: u8, rest: &str) -> Option<Practice> {
    // A time in parentheses is a part of a note
    let open = |range: &Range| {
        let before = &rest[..range.start];
        before.matches('(').count() > before.matches(')').count()
    };
    let mut ranges = time_ranges(rest);
    ranges.retain(|range| !open(range));
    let [range] = ranges.as_slice() else {
        return None;
    };
    let clock = |time: &Time| {
        (time.hour < 24 && time.minute < 60).then(|| format!("{:02}:{:02}", time.hour, time.minute))
    };
    let (starts_at, ends_at) = (clock(&range.from)?, clock(&range.to)?);
    if starts_at >= ends_at {
        return None;
    }
    let (before, mut notes) = hall_and_notes(&rest[..range.start]);
    let (after, more) = hall_and_notes(&rest[range.to.end..]);
    notes.extend(more);
    let venue = match (hall(without_kl(&before)), after) {
        (before, after) if after.is_empty() => before,
        (before, after) if before.is_empty() => after,
        _ => return None,
    };
    // Another day or a parenthesis on its own is more than a hall
    let other_day = venue
        .split(|c: char| !c.is_alphabetic())
        .any(|word| day_named(word).is_some());
    if other_day || venue.contains(['(', ')']) {
        return None;
    }
    Some(Practice {
        weekday,
        starts_at,
        ends_at,
        venue,
        note: notes.join(", "),
    })
}

/// What one side of the time says of the hall, and its notes, with no
/// contact details in either.
fn hall_and_notes(text: &str) -> (String, Vec<String>) {
    let clean = |text: &str| {
        let line = contacts::without_contacts(text, Times::Kept);
        hall(&contacts::shown(&line))
    };
    // Addresses first: `(at)` is no note
    let (kept, notes) = notes_of(&contacts::without_addresses(text));
    let notes = notes.iter().map(|note| clean(note));
    (
        clean(&kept),
        notes.filter(|note| !note.is_empty()).collect(),
    )
}

/// Takes out the texts in parentheses. Parentheses without a letter stay: they
/// can be a part of a phone number, as in `+46 (0)70`.
fn notes_of(text: &str) -> (String, Vec<String>) {
    let mut kept = String::new();
    let mut notes = Vec::new();
    let mut rest = text;
    while let Some(open) = rest.find('(') {
        let Some(length) = rest[open..].find(')') else {
            break;
        };
        let inside = &rest[open + 1..open + length];
        if inside.contains(char::is_alphabetic) {
            kept.push_str(&rest[..open]);
            kept.push(' ');
            notes.push(inside.to_string());
        } else {
            kept.push_str(&rest[..=open + length]);
        }
        rest = &rest[open + length + 1..];
    }
    kept.push_str(rest);
    (kept, notes)
}

/// The text before a time without the `kl.` that belongs to the time.
fn without_kl(before: &str) -> &str {
    let text = before.trim_end();
    let text = text.strip_suffix('.').unwrap_or(text);
    match text.char_indices().rev().nth(1) {
        Some((at, _)) if text[at..].eq_ignore_ascii_case("kl") => {
            let start = &text[..at];
            match start.ends_with(char::is_alphanumeric) {
                true => before,
                false => start,
            }
        }
        _ => before,
    }
}

/// A piece of a line without what separates it from the rest, and with one
/// space between its words.
fn hall(text: &str) -> String {
    let text = text.trim_matches(|c: char| c.is_whitespace() || ",;:.|·•-‐‑‒–—−".contains(c));
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn practice(weekday: u8, starts_at: &str, ends_at: &str, venue: &str, note: &str) -> Line {
        Line::Practice(Practice {
            weekday,
            starts_at: starts_at.to_string(),
            ends_at: ends_at.to_string(),
            venue: venue.to_string(),
            note: note.to_string(),
        })
    }

    #[test]
    fn every_weekday_singular_and_plural_is_read() {
        let days = [
            "Måndag", "Tisdag", "Onsdag", "Torsdag", "Fredag", "Lördag", "Söndag",
        ];
        for (number, day) in (1..).zip(days) {
            for written in [day.to_string(), format!("{}AR:", day.to_uppercase())] {
                let line = format!("{written} 17.00-18.30");
                assert_eq!(
                    read(&line),
                    practice(number, "17:00", "18:30", "", ""),
                    "{line}"
                );
            }
        }
    }

    #[test]
    fn each_way_to_write_the_time_is_read() {
        for time in [
            "17.00-18.30",
            "17.00 - 18.30",
            "17:00-18:30",
            "17.00–18.30",
            "kl. 17.00-18.30",
        ] {
            let line = format!("Måndag {time}");
            assert_eq!(read(&line), practice(1, "17:00", "18:30", "", ""), "{line}");
        }
        assert_eq!(
            read("Söndagar kl 9.00 - 10.00"),
            practice(7, "09:00", "10:00", "", "")
        );
    }

    #[test]
    fn the_hall_stands_before_or_after_the_time() {
        for line in [
            "Tisdagar: Example Hall 2, 17.00-18.30",
            "Tisdagar 17.00-18.30 Example Hall 2.",
            "Tisdagar 17.00-18.30, Example Hall 2",
        ] {
            assert_eq!(
                read(line),
                practice(2, "17:00", "18:30", "Example Hall 2", ""),
                "{line}"
            );
        }
    }

    #[test]
    fn text_in_parentheses_is_the_note() {
        assert_eq!(
            read("Onsdag Example Hall (the small one) 17.00-18.30 (from week 34)"),
            practice(
                3,
                "17:00",
                "18:30",
                "Example Hall",
                "the small one, from week 34"
            )
        );
    }

    #[test]
    fn contact_details_are_in_no_hall_or_note() {
        for line in [
            "Måndag Example Hall 070-123 45 67 17.00-18.30 (indoors, anna@club.example)",
            "Måndag 17.00-18.30 Example Hall, +46 (0)70 765 43 21 (indoors 0701234567)",
            "Måndag 17.00-18.30 Example Hall tel: 070 222 33 44 (indoors anna (at) club.example)",
            "Måndag anna (at) club.example Example Hall 17.00-18.30 (indoors) (070-123 45 67)",
        ] {
            assert_eq!(
                read(line),
                practice(1, "17:00", "18:30", "Example Hall", "indoors"),
                "{line}"
            );
        }
        assert_eq!(
            read("Måndag 17.00-18.30 (changing 16.45-17.00)"),
            practice(1, "17:00", "18:30", "", "changing 16.45-17.00")
        );
    }

    #[test]
    fn a_weekday_line_that_cannot_be_read_is_unread() {
        for line in [
            "Måndag Example Hall",
            "Måndag 17-18.30",
            "Måndag 17.00",
            "Måndag 18.30-17.00",
            "Måndag 17.00-25.00",
            "Måndag 17.00-18.00 och 19.00-20.00",
            "Måndag och onsdag 17.00-18.30",
            "Måndag-torsdag 17.00-18.30",
            "Måndag Example Hall 17.00-18.30 bring water",
            "Måndag (17.00-18.30)",
        ] {
            assert_eq!(read(line), Line::Unread, "{line}");
        }
    }

    #[test]
    fn a_line_that_does_not_start_with_a_weekday_is_neither() {
        for line in ["Example Hall 17.00-18.30", "Vi ses på måndag", ""] {
            assert_eq!(read(line), Line::Neither, "{line}");
        }
    }
}
