//! The texts of the weekend post that skali writes, one value per language
//! (ADR 0032 §7). The names of days and months are in `names`, and what an
//! admin has saved is used as written.

use super::names::Language;

pub(super) struct Texts {
    /// The line of the mail before the post text.
    pub lead: &'static str,
    /// The line that says why the mail has no picture, around the reason.
    pub no_picture: fn(&str) -> String,
    pub no_background: &'static str,
    pub games_do_not_fit: &'static str,
    pub not_drawn: &'static str,
    /// The mail's subject while none is saved.
    pub subject: &'static str,
    /// The three templates of the post text while none is saved.
    pub post_template: &'static str,
    pub line_template: &'static str,
    pub day_template: &'static str,
    /// The start of the picture's file name.
    pub file_name: &'static str,
}

const ENGLISH: Texts = Texts {
    lead: "Here is this week's post about the home games.",
    no_picture: |why| format!("The picture could not be made: {why}."),
    no_background: "there is no background picture",
    games_do_not_fit: "the games do not fit in the picture's text area",
    not_drawn: "the picture could not be drawn",
    subject: "Home games, {datum}",
    post_template: "🏀 This weekend's home games! 🏀\n\n{days}\n\nCome and cheer! 📣",
    line_template: "{time} {home} – {away}",
    day_template: "{Weekday} {day} {month}",
    file_name: "home-games",
};

const SWEDISH: Texts = Texts {
    lead: "Här är veckans inlägg om hemmamatcherna.",
    no_picture: |why| format!("Bilden kunde inte göras: {why}."),
    no_background: "det finns ingen bakgrundsbild",
    games_do_not_fit: "matcherna får inte plats i bildens textyta",
    not_drawn: "bilden gick inte att rita",
    subject: "Hemmamatcher helgen {datum}",
    post_template: "🏀 Helgens hemmamatcher! 🏀\n\n{days}\n\nKom och heja! 📣",
    line_template: "{time} {home} – {away}",
    day_template: "{Weekday} {day} {month}",
    file_name: "hemmamatcher",
};

/// The texts in `language`.
pub(super) fn of(language: Language) -> &'static Texts {
    match language {
        Language::English => &ENGLISH,
        Language::Swedish => &SWEDISH,
    }
}
