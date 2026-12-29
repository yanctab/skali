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
    /// The mail that says that the weekly mail is held, from the days of the
    /// weekend: its subject, and its text from the days, why and the address
    /// of the Weekend post page.
    pub held_subject: fn(&str) -> String,
    pub held_text: fn(&str, &str, &str) -> String,
    /// Why it is held. A name is too wide in a game.
    pub held_no_background: &'static str,
    pub held_home_too_wide: fn(&str) -> String,
    pub held_away_too_wide: fn(&str) -> String,
    pub held_do_not_fit: &'static str,
    pub held_not_drawn: &'static str,
    /// The mail's subject while none is saved.
    pub subject: &'static str,
    /// The three templates of the post text while none is saved.
    pub post_template: &'static str,
    pub line_template: &'static str,
    pub day_template: &'static str,
    /// The start of the picture's file name.
    pub file_name: &'static str,
    /// The notes of the Weekend post tile's card, from the days of the
    /// weekend: with its number of home games, and after its post has gone.
    pub home_games: fn(&str, usize) -> String,
    pub sent_for: fn(&str) -> String,
    pub not_ready: &'static str,
    /// The card's note while the weekly mail is held.
    pub held_note: &'static str,
}

const ENGLISH: Texts = Texts {
    lead: "Here is this week's post about the home games.",
    no_picture: |why| format!("The picture could not be made: {why}."),
    no_background: "there is no background picture",
    games_do_not_fit: "the games do not fit in the picture's text area",
    not_drawn: "the picture could not be drawn",
    held_subject: |days| format!("Weekly mail held: {days}"),
    held_text: |days, why, page| {
        format!(
            "The weekly mail with the post about the home games of {days} has not been sent: \
             the picture could not be made.\n\n{why}\n\n\
             The mail is sent once the picture can be made, until the weekend starts.\n\n{page}"
        )
    },
    held_no_background: "There is no background picture.",
    held_home_too_wide: |game| format!("Our team's name is too wide in {game}."),
    held_away_too_wide: |game| format!("The opponent's name is too wide in {game}."),
    held_do_not_fit: "The games do not fit in the picture's text area.",
    held_not_drawn: "The picture could not be drawn.",
    subject: "Home games, {datum}",
    post_template: "🏀 This weekend's home games! 🏀\n\n{days}\n\nCome and cheer! 📣",
    line_template: "{time} {home} – {away}",
    day_template: "{Weekday} {day} {month}",
    file_name: "home-games",
    home_games: |days, count| {
        let games = if count == 1 { "game" } else { "games" };
        format!("{days}: {count} home {games}")
    },
    sent_for: |days| format!("Sent for {days}"),
    not_ready: "Not ready: settings missing",
    held_note: "Weekly mail held",
};

const SWEDISH: Texts = Texts {
    lead: "Här är veckans inlägg om hemmamatcherna.",
    no_picture: |why| format!("Bilden kunde inte göras: {why}."),
    no_background: "det finns ingen bakgrundsbild",
    games_do_not_fit: "matcherna får inte plats i bildens textyta",
    not_drawn: "bilden gick inte att rita",
    held_subject: |days| format!("Veckomejlet hålls: {days}"),
    held_text: |days, why, page| {
        format!(
            "Veckomejlet med inlägget om hemmamatcherna {days} har inte skickats: \
             bilden kunde inte göras.\n\n{why}\n\n\
             Mejlet skickas när bilden kan göras, fram till att helgen börjar.\n\n{page}"
        )
    },
    held_no_background: "Det finns ingen bakgrundsbild.",
    held_home_too_wide: |game| format!("Vårt lags namn är för brett i {game}."),
    held_away_too_wide: |game| format!("Motståndarens namn är för brett i {game}."),
    held_do_not_fit: "Matcherna får inte plats i bildens textyta.",
    held_not_drawn: "Bilden gick inte att rita.",
    subject: "Hemmamatcher helgen {datum}",
    post_template: "🏀 Helgens hemmamatcher! 🏀\n\n{days}\n\nKom och heja! 📣",
    line_template: "{time} {home} – {away}",
    day_template: "{Weekday} {day} {month}",
    file_name: "hemmamatcher",
    home_games: |days, count| {
        let games = if count == 1 {
            "hemmamatch"
        } else {
            "hemmamatcher"
        };
        format!("{days}: {count} {games}")
    },
    sent_for: |days| format!("Skickat för {days}"),
    not_ready: "Inte klart: inställningar saknas",
    held_note: "Veckomejlet hålls",
};

/// The texts in `language`.
pub(super) fn of(language: Language) -> &'static Texts {
    match language {
        Language::English => &ENGLISH,
        Language::Swedish => &SWEDISH,
    }
}
