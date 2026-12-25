//! Taking the contact details out of a line of a team's page. Pure.

use std::cmp::Ordering;

/// Stands where a contact detail or a label was taken out, so that the names
/// on each side of it stay apart.
pub const SEPARATOR: char = '|';

/// The words before a name or a contact detail that are no part of either.
const LABELS: [&str; 12] = [
    "namn", "tel", "tfn", "telefon", "mobil", "mob", "mail", "mejl", "e-post", "epost", "e-mail",
    "email",
];

/// The fewest digits that are a phone number.
const PHONE_DIGITS: usize = 6;

/// Whether the digits of a time count towards a phone number.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Times {
    Counted,
    /// In a line about a weekday, where a stretch of nothing but times is one
    Kept,
}

/// The line without email addresses, and whatever is written together with
/// one.
pub fn without_addresses(line: &str) -> String {
    let line = ["(at)", "[at]", "(a)"]
        .iter()
        .fold(line.replace(['\u{ad}', '\u{200b}'], ""), |line, at| {
            line.replace(&format!(" {at} "), "@")
        });
    let words: Vec<&str> = line
        .split_whitespace()
        .map(|word| match word.contains('@') {
            true => address(word),
            false => word,
        })
        .collect();
    words.join(" ")
}

/// What stands in the place of an address: a parenthesis that it opens or
/// closes for a longer text stays.
fn address(word: &str) -> &'static str {
    let count = |parenthesis| word.matches(parenthesis).count();
    match count('(').cmp(&count(')')) {
        Ordering::Greater => "( |",
        Ordering::Equal => "|",
        Ordering::Less => "| )",
    }
}

/// The line without phone numbers, email addresses and their labels.
pub fn without_contacts(line: &str, times: Times) -> String {
    let words = without_phone_numbers(&without_addresses(line), times);
    spaced_colons(&words)
        .split_whitespace()
        .map(|word| {
            let label = word.trim_end_matches([':', '.']).to_lowercase();
            match LABELS.contains(&label.as_str()) {
                true => "|",
                false => word,
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// A space after each colon that is not in a time, so that a label stands on
/// its own.
fn spaced_colons(line: &str) -> String {
    let mut spaced = String::new();
    let mut after_digit = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        spaced.push(c);
        if c == ':' && !(after_digit && chars.peek().is_some_and(char::is_ascii_digit)) {
            spaced.push(' ');
        }
        after_digit = c.is_ascii_digit();
    }
    spaced
}

/// Whether there is nothing in the stretch but times and time ranges, such as
/// `17-18.30`.
fn only_times(stretch: &str) -> bool {
    let joined = stretch
        .split(['‐', '‑', '‒', '–', '—', '−', '-'])
        .map(str::trim)
        .collect::<Vec<_>>()
        .join("-");
    // An hour, with or without minutes, and whether it has them
    let time = |text: &str| {
        let (hour, minute) = match text.split_once('.') {
            Some((hour, minute)) => (hour, Some(minute)),
            None => (text, None),
        };
        let number = |text: &str, digits: std::ops::RangeInclusive<usize>, below: u32| {
            digits.contains(&text.len()) && text.parse::<u32>().is_ok_and(|n| n < below)
        };
        let is_time = number(hour, 1..=2, 24) && minute.is_none_or(|m| number(m, 2..=2, 60));
        is_time.then_some(minute.is_some())
    };
    let mut words = joined
        .split_whitespace()
        .map(|word| word.trim_matches(|c: char| "().,/-".contains(c)))
        .filter(|word| !word.is_empty())
        .peekable();
    words.peek().is_some()
        && words.all(|word| match word.split_once('-') {
            Some((from, to)) => {
                matches!((time(from), time(to)), (Some(a), Some(b)) if a || b)
            }
            None => time(word) == Some(true),
        })
}

/// Takes out each stretch of digits, and what is written between them, that
/// is long enough to be a phone number.
fn without_phone_numbers(line: &str, times: Times) -> String {
    let in_number = |c: char| c.is_ascii_digit() || " +-()./‐‑‒–—−".contains(c);
    let mut kept = String::new();
    let mut rest = line;
    while !rest.is_empty() {
        let end = rest.find(|c| !in_number(c)).unwrap_or(rest.len());
        if end == 0 {
            let other = rest.find(in_number).unwrap_or(rest.len());
            kept.push_str(&rest[..other]);
            rest = &rest[other..];
            continue;
        }
        let stretch = &rest[..end];
        let few = stretch.chars().filter(char::is_ascii_digit).count() < PHONE_DIGITS;
        match few || times == Times::Kept && only_times(stretch) {
            true => kept.push_str(stretch),
            false => kept.push_str(" | "),
        }
        rest = &rest[end..];
    }
    kept
}

/// A line without contact details as it is shown to a reader.
pub fn shown(line: &str) -> String {
    let words = line.split(|c: char| c.is_whitespace() || c == SEPARATOR);
    words
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}
