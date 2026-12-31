//! The three text templates and their placeholders.

use chrono::{Datelike, NaiveDate};

use super::names::{capitalized, month, month_short, weekday, Language};
use super::rows::{Day, Row};
use super::texts;

#[cfg(test)]
mod tests;

const POST_PLACEHOLDERS: &[&str] = &["days"];
const LINE_PLACEHOLDERS: &[&str] = &[
    "time", "home", "away", "team", "opponent", "venue", "series",
];
const DAY_PLACEHOLDERS: &[&str] = &["weekday", "Weekday", "day", "month", "monthnum"];
/// `datum` is what `date` was called, which a saved subject may still have.
const SUBJECT_PLACEHOLDERS: &[&str] = &["date", "datum"];

/// Around the weekday while a heading is filled in, and in the place of a
/// side that a game has not: a character that no template holds.
const MARK: char = '\0';

/// Whether every `{` is closed by a `}` before the next `{`, and every `}`
/// closes one: a stray brace would be sent as it stands.
pub fn braces_paired(template: &str) -> bool {
    let mut open = false;
    for c in template.chars() {
        match c {
            '{' if open => return false,
            '{' => open = true,
            '}' if !open => return false,
            '}' => open = false,
            _ => {}
        }
    }
    !open
}

/// Whether the subject of the weekly mail has no placeholder but its own.
pub fn knows_subject(template: &str) -> bool {
    let mut known = true;
    fill(template, |name| {
        known &= SUBJECT_PLACEHOLDERS.contains(&name);
        None
    });
    known
}

/// The subject of the weekly mail of a weekend. `{date}` is its two days,
/// as `3–4 januari`, with the month's name in `language`.
pub fn subject(
    template: &str,
    saturday: NaiveDate,
    sunday: NaiveDate,
    language: Language,
) -> String {
    let first_month = if saturday.month() == sunday.month() {
        String::new()
    } else {
        format!(" {}", month(saturday, language))
    };
    let dates = format!(
        "{}{first_month}–{} {}",
        saturday.day(),
        sunday.day(),
        month(sunday, language)
    );
    fill(template, |name| {
        SUBJECT_PLACEHOLDERS.contains(&name).then(|| dates.clone())
    })
}

/// A piece of a day heading.
#[derive(Debug, PartialEq)]
pub struct Part {
    pub text: String,
    /// Whether it is the name of the weekday.
    pub weekday: bool,
}

#[derive(Debug)]
pub struct Templates {
    post: String,
    line: String,
    day: String,
}

impl Templates {
    /// The templates, the default of `language` where none is given.
    pub fn new(
        language: Language,
        post: Option<&str>,
        line: Option<&str>,
        day: Option<&str>,
    ) -> Result<Templates, String> {
        let checked = |kind, given: Option<&str>, default, known: &[&str]| {
            let template = given.unwrap_or(default);
            let mut unknown = None;
            fill(template, |name| {
                if !known.contains(&name) {
                    unknown.get_or_insert_with(|| name.to_string());
                }
                None
            });
            match unknown {
                Some(name) => Err(format!(
                    "unknown placeholder {{{name}}} in the {kind} template"
                )),
                None => Ok(template.to_string()),
            }
        };
        let default = texts::of(language);
        Ok(Templates {
            post: checked("post", post, default.post_template, POST_PLACEHOLDERS)?,
            line: checked("line", line, default.line_template, LINE_PLACEHOLDERS)?,
            day: checked("day", day, default.day_template, DAY_PLACEHOLDERS)?,
        })
    }

    /// The heading of a day, in the picture and in the text.
    pub fn heading(&self, date: NaiveDate, language: Language) -> String {
        self.heading_parts(date, language)
            .into_iter()
            .map(|part| part.text)
            .collect()
    }

    /// The heading of a day, with the weekday apart from the rest.
    pub fn heading_parts(&self, date: NaiveDate, language: Language) -> Vec<Part> {
        let weekday = weekday(date, language);
        let marked = |weekday: String| format!("{MARK}{weekday}{MARK}");
        let heading = fill(&self.day, |name| match name {
            "weekday" => Some(marked(weekday.to_lowercase())),
            "Weekday" => Some(marked(capitalized(weekday))),
            "day" => Some(date.day().to_string()),
            "month" => Some(month_short(date, language).to_string()),
            "monthnum" => Some(date.month().to_string()),
            _ => None,
        });
        heading
            .split(MARK)
            .enumerate()
            .filter(|(_, text)| !text.is_empty())
            .map(|(at, text)| Part {
                text: text.to_string(),
                // Every other piece is between two marks
                weekday: at % 2 == 1,
            })
            .collect()
    }

    /// The post text.
    pub fn render(&self, days: &[Day], language: Language) -> String {
        let days: Vec<String> = days
            .iter()
            .map(|day| {
                let mut lines = vec![self.heading(day.date, language)];
                lines.extend(day.rows.iter().map(|row| self.game_line(row)));
                lines.join("\n")
            })
            .collect();
        let days = days.join("\n\n");
        fill(&self.post, |name| (name == "days").then(|| days.clone()))
    }

    /// The line of a row: `home` is our team and `away` whom it meets, as
    /// the picture draws them; without a team of ours, the two clubs.
    fn game_line(&self, row: &Row) -> String {
        let team = row.chips.first().or(row.host.as_ref());
        let opponent = row.opponent.as_ref().or(row.chips.get(1));
        // A side that a game without one of our teams lacks is marked, to
        // take its dash away
        let lacking = if row.chips.is_empty() {
            MARK.to_string()
        } else {
            String::new()
        };
        let team = team.cloned().unwrap_or_else(|| lacking.clone());
        let opponent = opponent.cloned().unwrap_or(lacking);
        let line = fill(&self.line, |name| match name {
            "time" => Some(row.starts_at.format("%H:%M").to_string()),
            "home" | "team" => Some(team.clone()),
            "away" | "opponent" => Some(opponent.clone()),
            "venue" => Some(row.venue.clone()),
            "series" => Some(row.series.clone().unwrap_or_default()),
            _ => None,
        });
        without_marks(line)
    }
}

/// The line without the marks of a missing side, each with the dash that
/// joined it to the rest: the one after it, else the one before it.
fn without_marks(mut line: String) -> String {
    let dash = ['-', '–', '—'];
    while let Some((before, after)) = line.split_once(MARK) {
        let dashed_after = after.trim_start().strip_prefix(dash);
        let (before, after) = match (dashed_after, before.trim_end().strip_suffix(dash)) {
            (Some(after), _) => (before, after.trim_start()),
            (None, Some(before)) => (before.trim_end(), after),
            (None, None) => (before, after.trim_start()),
        };
        line = match after {
            "" => before.trim_end().to_string(),
            _ => format!("{before}{after}"),
        };
    }
    line
}

/// The template with each `{name}` that `value` knows replaced, once: what
/// is filled in is not read again. The others stay as they are.
fn fill(template: &str, mut value: impl FnMut(&str) -> Option<String>) -> String {
    let mut filled = String::new();
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        filled.push_str(&rest[..open]);
        rest = &rest[open..];
        let Some(close) = rest.find('}') else {
            break;
        };
        match value(&rest[1..close]) {
            Some(value) => filled.push_str(&value),
            None => filled.push_str(&rest[..=close]),
        }
        rest = &rest[close + 1..];
    }
    filled.push_str(rest);
    filled
}
