//! Weekday and month names, one set per language.

use chrono::{Datelike, NaiveDate};
use skali_module_api::Ctx;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Language {
    #[default]
    Swedish,
    English,
}

/// The language in force in the deployment (ADR 0032).
pub fn in_force(ctx: &Ctx) -> Language {
    ctx.language().pick(Language::English, Language::Swedish)
}

const SWEDISH_DAYS: [&str; 7] = [
    "måndag", "tisdag", "onsdag", "torsdag", "fredag", "lördag", "söndag",
];
const ENGLISH_DAYS: [&str; 7] = [
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
    "Sunday",
];
const SWEDISH_MONTHS: [&str; 12] = [
    "jan", "feb", "mar", "apr", "maj", "jun", "jul", "aug", "sep", "okt", "nov", "dec",
];
const SWEDISH_FULL_MONTHS: [&str; 12] = [
    "januari",
    "februari",
    "mars",
    "april",
    "maj",
    "juni",
    "juli",
    "augusti",
    "september",
    "oktober",
    "november",
    "december",
];
const ENGLISH_FULL_MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
const ENGLISH_MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// The name of the day of the week, as the language writes it in a sentence.
pub fn weekday(date: NaiveDate, language: Language) -> &'static str {
    let days = match language {
        Language::Swedish => SWEDISH_DAYS,
        Language::English => ENGLISH_DAYS,
    };
    days[date.weekday().num_days_from_monday() as usize]
}

/// The short name of the month.
pub fn month_short(date: NaiveDate, language: Language) -> &'static str {
    let months = match language {
        Language::Swedish => SWEDISH_MONTHS,
        Language::English => ENGLISH_MONTHS,
    };
    months[date.month0() as usize]
}

/// The full name of the month, as the mail's subject writes it.
pub fn month(date: NaiveDate, language: Language) -> &'static str {
    let months = match language {
        Language::Swedish => SWEDISH_FULL_MONTHS,
        Language::English => ENGLISH_FULL_MONTHS,
    };
    months[date.month0() as usize]
}

/// The word with a capital first letter.
pub fn capitalized(word: &str) -> String {
    let mut letters = word.chars();
    match letters.next() {
        Some(first) => first.to_uppercase().chain(letters).collect(),
        None => String::new(),
    }
}
