//! The coaches and practices in the introduction of a team's page. Pure.

use skali_module_api::serde::Serialize;

use crate::practices::{self, Line, Practice};

/// A coach, with the heading they stand under.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Coach {
    pub name: String,
    pub role: String,
}

/// What was read of an introduction. No phone number or email address is in
/// any of it.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Reading {
    pub coaches: Vec<Coach>,
    pub practices: Vec<Practice>,
    /// The lines in a list of coaches that are neither a name nor contact
    /// details.
    pub unread: Vec<String>,
}

/// Reads the coaches under the `coach_headings` and the weekly practices,
/// block by block.
pub fn read(
    blocks: &[Vec<String>],
    coach_headings: &[String],
    other_headings: &[String],
) -> Reading {
    let headings = Headings {
        coach: coach_headings,
        other: other_headings,
    };
    let mut read = Reading::default();
    for block in blocks {
        // The role of the list that is being read, if one is
        let mut role: Option<String> = None;
        // Whether that list has had a coach or contact details, after which
        // a blank line ends it
        let mut begun = false;
        for line in block {
            if line.trim().is_empty() {
                role = role.filter(|_| !begun);
                continue;
            }
            // No day is a name, with a time or without one
            if practices::starts_with_weekday(line) {
                match practices::read(line) {
                    Line::Practice(practice) => read.practices.push(practice),
                    Line::Unread => {
                        let line = without_contacts(line, Times::Kept);
                        read.unread.push(shown(&line));
                    }
                    Line::Neither => {}
                }
                // Asked of the line as written: a time is not a phone number
                if practices::has_time_range(line) {
                    role = None;
                }
                continue;
            }
            let line = without_contacts(line, Times::Counted);
            let (start, rest) = match headings.find(&line) {
                Some((Heading::Coach(heading), rest)) => {
                    role = Some(heading);
                    begun = false;
                    (true, rest)
                }
                Some((Heading::Other, _)) => {
                    role = None;
                    continue;
                }
                None => (false, line.as_str()),
            };
            let Some(role) = &role else { continue };
            if start && rest.is_empty() {
                continue;
            }
            match names(rest, &headings) {
                Some(names) => {
                    begun = true;
                    for name in names {
                        read.add(name, role);
                    }
                }
                None => read.unread.push(shown(rest)),
            }
        }
    }
    read
}

impl Reading {
    /// Adds a coach; a name counts once, with its first role.
    fn add(&mut self, name: String, role: &str) {
        let known = name.to_lowercase();
        if !self.coaches.iter().any(|c| c.name.to_lowercase() == known) {
            self.coaches.push(Coach {
                name,
                role: role.to_string(),
            });
        }
    }
}

enum Heading {
    Coach(String),
    Other,
}

struct Headings<'a> {
    coach: &'a [String],
    other: &'a [String],
}

impl Headings<'_> {
    /// The heading that `text` is, with neither case nor a colon at the end
    /// mattering.
    fn of(&self, text: &str) -> Option<Heading> {
        let written = |heading: &str| {
            let heading = heading.trim();
            let heading = heading.strip_suffix(':').unwrap_or(heading);
            heading.trim_end().to_string()
        };
        let sought = written(text).to_lowercase();
        let found = |headings: &[String]| {
            let mut headings = headings.iter().map(|heading| written(heading));
            headings.find(|heading| heading.to_lowercase() == sought)
        };
        found(self.coach)
            .map(Heading::Coach)
            .or_else(|| found(self.other).map(|_| Heading::Other))
    }

    /// The heading of a line, and what the line has after it: a line is a
    /// heading, or starts with one and a colon.
    fn find<'l>(&self, line: &'l str) -> Option<(Heading, &'l str)> {
        let line = line.trim_matches(SEPARATOR).trim();
        if let Some(heading) = self.of(line) {
            return Some((heading, ""));
        }
        let (start, rest) = line.split_once(':')?;
        let rest = rest.trim_matches(SEPARATOR).trim();
        Some((self.of(start)?, rest))
    }
}

/// Stands where a contact detail or a label was taken out, so that the names
/// on each side of it stay apart.
const SEPARATOR: char = '|';

/// The words before a name or a contact detail that are no part of either.
const LABELS: [&str; 12] = [
    "namn", "tel", "tfn", "telefon", "mobil", "mob", "mail", "mejl", "e-post", "epost", "e-mail",
    "email",
];

/// The fewest digits that are a phone number.
const PHONE_DIGITS: usize = 6;

/// Whether the digits of a time count towards a phone number.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Times {
    Counted,
    /// In a line about a weekday, where a stretch of nothing but times is one
    Kept,
}

/// The line without phone numbers, email addresses and their labels.
fn without_contacts(line: &str, times: Times) -> String {
    let line = ["(at)", "[at]", "(a)"]
        .iter()
        .fold(line.replace(['\u{ad}', '\u{200b}'], ""), |line, at| {
            line.replace(&format!(" {at} "), "@")
        });
    // An address and whatever is written together with it
    let words: Vec<&str> = line
        .split_whitespace()
        .map(|word| match word.contains('@') {
            true => "|",
            false => word,
        })
        .collect();
    let words = without_phone_numbers(&words.join(" "), times);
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
fn shown(line: &str) -> String {
    let words = line.split(|c: char| c.is_whitespace() || c == SEPARATOR);
    words
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// The names on a line: none when it has only contact details, and no answer
/// when it is something else than names.
fn names(line: &str, headings: &Headings) -> Option<Vec<String>> {
    // `Anna Example: 070-...` is a name before its contact details
    let contacts = line.contains(SEPARATOR);
    line.replace(" och ", ",")
        .split([',', '&', '/', SEPARATOR])
        .map(|part| part.trim_matches(|c: char| c.is_whitespace() || "-–—;.()·•*".contains(c)))
        .map(|part| match contacts {
            true => part.trim_end_matches(':'),
            false => part,
        })
        .filter(|part| !part.is_empty())
        .map(|part| is_name(part, headings).then(|| part.to_string()))
        .collect()
}

/// 1 to 5 words that each start with an upper-case letter, without digits,
/// none of them a heading.
fn is_name(part: &str, headings: &Headings) -> bool {
    let words: Vec<&str> = part.split_whitespace().collect();
    (1..=5).contains(&words.len())
        && headings.of(part).is_none()
        && words.iter().all(|word| {
            word.starts_with(char::is_uppercase)
                && !word.contains(|c: char| c.is_numeric() || c == ':')
                && headings.of(word).is_none()
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::source;

    /// Reads one block, a line a line, with these headings.
    fn read_with(text: &str, coach: &[String], other: &[String]) -> Reading {
        read(&[text.lines().map(str::to_string).collect()], coach, other)
    }

    fn reading(text: &str) -> Reading {
        let defaults = source::defaults();
        read_with(text, &defaults.coach_headings, &defaults.other_headings)
    }

    /// Each coach as `name (role)`.
    fn coaches(read: &Reading) -> Vec<String> {
        read.coaches
            .iter()
            .map(|coach| format!("{} ({})", coach.name, coach.role))
            .collect()
    }

    #[test]
    fn each_default_coach_heading_starts_a_list() {
        for heading in ["Tränare", "Assisterande tränare", "Coacher", "Ledare"] {
            let found = reading(&format!("{}:\nAnna Example", heading.to_uppercase()));
            assert_eq!(coaches(&found), [format!("Anna Example ({heading})")]);
        }
    }

    #[test]
    fn a_name_on_the_heading_s_line_and_a_name_label_count() {
        let found = reading("Ledare: Anna Example\nNamn: Bertil Example\nNamn:Cecilia Example");
        assert_eq!(
            coaches(&found),
            [
                "Anna Example (Ledare)",
                "Bertil Example (Ledare)",
                "Cecilia Example (Ledare)"
            ]
        );
    }

    #[test]
    fn contact_details_are_taken_off() {
        let found = reading(
            "Tränare\nAnna Example 070-123 45 67\nanna@club.example\nTel: +46 (0)70 123 45 67\n\
             Bertil Example, bertil@club.example\nMobil 0701234567, E-post: c@club.example",
        );
        let names: Vec<&str> = found.coaches.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(
            (names, found.unread),
            (vec!["Anna Example", "Bertil Example"], Vec::<String>::new())
        );
    }

    #[test]
    fn the_typical_shapes_are_read() {
        let shapes = [
            "Tränare\nAnna Example\nanna@club.example\n070-123 45 67\n",
            "Tränare\nAnna Example 070-123 45 67\nanna@club.example\nBertil Example\n\
             Cecilia Example\n",
            "Ledare: Anna Example\n070-123 45 67\nanna@club.example",
        ];
        let found: Vec<(Vec<String>, usize)> = shapes
            .into_iter()
            .map(|shape| {
                let read = reading(shape);
                (coaches(&read), read.unread.len())
            })
            .collect();
        let named = |names: &[&str], role: &str| {
            let coaches = names.iter().map(|name| format!("{name} ({role})"));
            (coaches.collect::<Vec<_>>(), 0)
        };
        assert_eq!(
            found,
            [
                named(&["Anna Example"], "Tränare"),
                named(
                    &["Anna Example", "Bertil Example", "Cecilia Example"],
                    "Tränare"
                ),
                named(&["Anna Example"], "Ledare"),
            ]
        );
    }

    #[test]
    fn several_names_on_one_line_are_split() {
        let found = reading("Tränare\nAnna Example, Bertil och Cecilia Example & David/Erik");
        let names: Vec<&str> = found.coaches.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(
            names,
            ["Anna Example", "Bertil", "Cecilia Example", "David", "Erik"]
        );
    }

    #[test]
    fn several_coach_headings_give_each_coach_its_role_and_a_name_counts_once() {
        let found = reading(
            "Tränare\nAnna Example\nAssisterande tränare\nBertil Example\nanna example\n\
             Ledare: Anna Example",
        );
        assert_eq!(
            coaches(&found),
            [
                "Anna Example (Tränare)",
                "Bertil Example (Assisterande tränare)"
            ]
        );
    }

    #[test]
    fn the_headings_are_those_of_the_source() {
        let found = read_with(
            "Tränare\nAnna Example\nInstruktörer\nBertil Example\nKassör\nCecilia Example",
            &["Instruktörer:".to_string()],
            &["kassör".to_string()],
        );
        assert_eq!(coaches(&found), ["Bertil Example (Instruktörer)"]);
    }

    fn names_of(text: &str) -> Vec<String> {
        reading(text).coaches.into_iter().map(|c| c.name).collect()
    }

    #[test]
    fn a_list_ends_at_a_blank_line() {
        assert_eq!(
            names_of("Tränare\nAnna Example\n\nBertil Example"),
            ["Anna Example"]
        );
        assert_eq!(
            names_of("Tränare\n070-123 45 67\n\nBertil Example"),
            [""; 0]
        );
    }

    #[test]
    fn a_blank_line_right_after_the_heading_does_not_end_the_list() {
        assert_eq!(names_of("Tränare\n\n\nAnna Example"), ["Anna Example"]);
    }

    #[test]
    fn a_list_ends_at_a_coach_heading_which_starts_the_next() {
        assert_eq!(
            coaches(&reading("Tränare\nAnna Example\nLedare\nBertil Example")),
            ["Anna Example (Tränare)", "Bertil Example (Ledare)"]
        );
    }

    #[test]
    fn a_list_ends_at_another_heading() {
        for other in ["Kontaktperson", "Kontaktperson: Bertil Example"] {
            let text = format!("Tränare\nAnna Example\n{other}\nCecilia Example");
            assert_eq!(names_of(&text), ["Anna Example"]);
        }
    }

    #[test]
    fn a_list_ends_at_a_practice_line() {
        for practice in [
            "Måndag 17.00-18.30 Example Hall",
            "Tisdagar: Example Hall 17:00 – 18:30",
            "Söndagar kl. 9.00 - 10.00",
        ] {
            let text = format!("Tränare\nAnna Example\n{practice}\nBertil Example");
            let found = reading(&text);
            assert_eq!(
                (coaches(&found), found.unread.len()),
                (vec!["Anna Example (Tränare)".to_string()], 0),
                "{practice}"
            );
        }
    }

    #[test]
    fn a_list_ends_at_the_end_of_the_block() {
        let defaults = source::defaults();
        let blocks = [
            vec!["Tränare".to_string(), "Anna Example".to_string()],
            vec!["Bertil Example".to_string()],
        ];
        let found = read(&blocks, &defaults.coach_headings, &defaults.other_headings);
        assert_eq!(coaches(&found), ["Anna Example (Tränare)"]);
    }

    #[test]
    fn a_free_text_line_is_unread_and_the_coaches_after_it_are_read() {
        let found = reading(
            "Tränare\nAnna Example\nVi tränar ute när vädret tillåter\n\
             Ring 070-123 45 67 eller mejla anna@club.example vid frågor\n\
             Måndagar Example Hall\nMaterialare:\nHej, alla är välkomna\n\
             Bertil Example: 070-123 45 67",
        );
        let names: Vec<&str> = found.coaches.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(
            (names, found.unread.clone()),
            (
                vec!["Anna Example", "Bertil Example"],
                [
                    "Vi tränar ute när vädret tillåter",
                    "Ring eller mejla vid frågor",
                    "Måndagar Example Hall",
                    "Materialare:",
                    "Hej, alla är välkomna",
                ]
                .map(str::to_string)
                .to_vec()
            )
        );
    }
}
