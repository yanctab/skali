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
    /// Why there is no picture when a name is too wide in a game.
    pub home_too_wide: fn(&str) -> String,
    pub away_too_wide: fn(&str) -> String,
    pub not_drawn: &'static str,
    /// The mail that says that the weekly mail is held, from the days of the
    /// weekend: its subject, and its text from the days, why and the what to do and the
    /// address of the Weekend post page.
    pub held_subject: fn(&str) -> String,
    pub held_text: fn(&str, &str, &str, &str) -> String,
    /// What to do about it: a missing background is uploaded, after which the
    /// mail goes; a background that cannot be drawn is replaced; else it is
    /// mailed by hand.
    pub held_upload: &'static str,
    pub held_new_background: &'static str,
    pub held_by_hand: &'static str,
    /// Why it is held. A name is too wide in a game.
    pub held_no_background: &'static str,
    pub held_home_too_wide: fn(&str) -> String,
    pub held_away_too_wide: fn(&str) -> String,
    pub held_do_not_fit: &'static str,
    pub held_not_drawn: &'static str,
    /// A weekday and a time as they stand in a sentence.
    pub day_at: fn(&str, &str) -> String,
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
    home_too_wide: |game| format!("the home team's name is too wide in {game}"),
    away_too_wide: |game| format!("the opponent's name is too wide in {game}"),
    not_drawn: "the picture could not be drawn",
    held_subject: |days| format!("Weekly mail held: {days}"),
    held_text: |days, why, todo, page| {
        format!(
            "The weekly mail with the post about the home games of {days} has not been sent: \
             the picture could not be made.\n\n{why}\n\n\
             {todo}\n\n{page}"
        )
    },
    held_upload: "Upload one on the Picture tab of Weekend post settings. \
                  The mail is then sent, until the weekend starts.",
    held_new_background: "Upload a new background on the Picture tab of Weekend post settings. \
                          The mail is then sent, until the weekend starts.",
    held_by_hand: "To send it now, mail it by hand from the Weekend post page, where you can \
                   shorten a name or untick games for that send. The weekly mail goes by itself \
                   only if the calendar or the picture settings change so that the picture can \
                   be made, before the weekend starts.",
    held_no_background: "There is no background picture.",
    held_home_too_wide: |game| format!("The home team's name is too wide in {game}."),
    held_away_too_wide: |game| format!("The opponent's name is too wide in {game}."),
    held_do_not_fit: "The games do not fit in the picture's text area.",
    held_not_drawn: "The picture could not be drawn.",
    day_at: |day, time| format!("{day} {time}"),
    subject: "Home games, {date}",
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
    home_too_wide: |game| format!("hemmalagets namn är för brett i {game}"),
    away_too_wide: |game| format!("motståndarens namn är för brett i {game}"),
    not_drawn: "bilden gick inte att rita",
    held_subject: |days| format!("Veckoutskicket hålls: {days}"),
    held_text: |days, why, todo, page| {
        format!(
            "Veckoutskicket med inlägget om hemmamatcherna {days} har inte skickats: \
             bilden kunde inte göras.\n\n{why}\n\n\
             {todo}\n\n{page}"
        )
    },
    held_upload: "Ladda upp en bakgrund på fliken Bild i Inställningar för helginlägget. \
                  Mejlet skickas sedan, fram till att helgen börjar.",
    held_new_background: "Ladda upp en ny bakgrund på fliken Bild i Inställningar för \
                          helginlägget. Mejlet skickas sedan, fram till att helgen börjar.",
    held_by_hand: "Skicka det nu genom att mejla inlägget för hand från sidan Helginlägg, \
                   där du kan korta ett namn och avmarkera matcher för det utskicket. \
                   Veckoutskicket går iväg av sig självt bara om kalendern eller \
                   bildinställningarna ändras så att bilden kan göras, innan helgen börjar.",
    held_no_background: "Det finns ingen bakgrundsbild.",
    held_home_too_wide: |game| format!("Hemmalagets namn är för brett i {game}."),
    held_away_too_wide: |game| format!("Motståndarens namn är för brett i {game}."),
    held_do_not_fit: "Matcherna får inte plats i bildens textyta.",
    held_not_drawn: "Bilden gick inte att rita.",
    day_at: |day, time| format!("{day} kl. {time}"),
    subject: "Hemmamatcher helgen {date}",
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
    held_note: "Veckoutskicket hålls",
};

/// The texts in `language`.
pub(super) fn of(language: Language) -> &'static Texts {
    match language {
        Language::English => &ENGLISH,
        Language::Swedish => &SWEDISH,
    }
}
