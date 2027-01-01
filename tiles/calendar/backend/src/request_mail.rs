//! The mail with the requests for new times, in the language in force
//! (ADR 0032 §7).

use std::collections::HashMap;

use chrono::{DateTime, Datelike, NaiveDate, NaiveTime, TimeDelta, Utc};
use chrono_tz::Tz;
use skali_module_api::Ctx;
use tile_teams_api::Team;

use crate::aside::Aside;
use crate::check::{Colour, Filling, Verdict};
use crate::clashes::{self, Mark};
use crate::events::Listed;
use crate::handling::Review;
use crate::post::names;
use crate::requests::Suggestion;

/// The Game schedule with "Requests" on, where the requests are.
const PAGE: &str = "/calendar/games?requests=true";

/// What the mail says of one game.
pub struct Game<'a> {
    pub game: &'a Listed,
    /// The coming matches, which its clashes today are among.
    pub coming: &'a [Listed],
    pub teams: &'a HashMap<String, Team>,
    pub margin: TimeDelta,
    pub aside: &'a Aside,
    pub suggestions: &'a [Suggestion],
    /// Of each suggestion, in their order.
    pub verdicts: &'a [Verdict],
    pub comment: &'a str,
}

struct Texts {
    subject: fn(usize) -> String,
    asks: fn(&str) -> String,
    now: &'static str,
    all_day: &'static str,
    clashes_today: &'static str,
    suggested: &'static str,
    between: fn(&str, &str) -> String,
    gathering: fn(&str) -> String,
    any_time: &'static str,
    little_room: &'static str,
    clash: &'static str,
    tight: &'static str,
    same_cup: &'static str,
    not_final: &'static str,
    asked: &'static str,
    drafted: &'static str,
    comment: &'static str,
    link: &'static str,
    taken_back_subject: &'static str,
    taken_back: fn(&str) -> String,
    answers_subject: fn(usize) -> String,
    answers: &'static str,
    accepted: &'static str,
    in_progress: &'static str,
    declined: &'static str,
    agreed: &'static str,
    new_suggestion: &'static str,
    answers_link: &'static str,
    requested: &'static str,
    was: &'static str,
    moved: &'static str,
    moved_as_agreed: &'static str,
    moved_not_as_agreed: &'static str,
    gone: &'static str,
}

const ENGLISH: Texts = Texts {
    subject: |games| match games {
        1 => "Request for new game times (1 game)".to_string(),
        _ => format!("Request for new game times ({games} games)"),
    },
    asks: |name| format!("{name} asks for new game times."),
    now: "Now",
    all_day: "all day",
    clashes_today: "Clashes today:",
    suggested: "Suggested times, the best first:",
    between: |from, to| format!("between {from} and {to}"),
    gathering: |time| format!("gathering {time}"),
    any_time: "any time",
    little_room: "Warning, little room:",
    clash: "Clash",
    tight: "Tight",
    same_cup: "Same cup",
    not_final: "Not final",
    asked: "asked for in a request",
    drafted: "another game in this request",
    comment: "Comment",
    link: "The request is in the Game schedule:",
    taken_back_subject: "A request for a new game time is taken back",
    taken_back: |name| format!("{name} has taken back the request for a new time of this game."),
    answers_subject: |games| match games {
        1 => "Answers about new game times (1 game)".to_string(),
        _ => format!("Answers about new game times ({games} games)"),
    },
    answers: "Answers to the requests for new game times.",
    accepted: "Accepted",
    in_progress: "In progress",
    declined: "Declined",
    agreed: "Agreed time",
    new_suggestion: "New suggestion",
    answers_link: "The requests are in the Game schedule:",
    requested: "Requested",
    was: "Was",
    moved: "The game has moved.",
    moved_as_agreed: "The game has moved to the agreed time.",
    moved_not_as_agreed: "The game has moved, but not to the agreed time.",
    gone: "The game is no longer in the calendar.",
};

const SWEDISH: Texts = Texts {
    subject: |games| match games {
        1 => "Begäran om nya matchtider (1 match)".to_string(),
        _ => format!("Begäran om nya matchtider ({games} matcher)"),
    },
    asks: |name| format!("{name} ber om nya matchtider."),
    now: "Nu",
    all_day: "hela dagen",
    clashes_today: "Krockar i dag:",
    suggested: "Föreslagna tider, den bästa först:",
    between: |from, to| format!("mellan {from} och {to}"),
    gathering: |time| format!("samling {time}"),
    any_time: "valfri tid",
    little_room: "Varning, knappt om plats:",
    clash: "Krock",
    tight: "Snävt",
    same_cup: "Samma cup",
    not_final: "Preliminär",
    asked: "önskad i en begäran",
    drafted: "en annan match i samma begäran",
    comment: "Kommentar",
    link: "Begäran finns i matchschemat:",
    taken_back_subject: "Ett önskemål om ny matchtid är återtaget",
    taken_back: |name| {
        format!("{name} har tagit tillbaka sin begäran om ny tid för den här matchen.")
    },
    answers_subject: |games| match games {
        1 => "Svar om nya matchtider (1 match)".to_string(),
        _ => format!("Svar om nya matchtider ({games} matcher)"),
    },
    answers: "Svar på begärandena om nya matchtider.",
    accepted: "Godkänd",
    in_progress: "Pågår",
    declined: "Avböjd",
    agreed: "Överenskommen tid",
    new_suggestion: "Nytt förslag",
    answers_link: "Begärandena finns i matchschemat:",
    requested: "Begärd",
    was: "Tidigare",
    moved: "Matchen är flyttad.",
    moved_as_agreed: "Matchen är flyttad till den överenskomna tiden.",
    moved_not_as_agreed: "Matchen är flyttad, men inte till den överenskomna tiden.",
    gone: "Matchen finns inte längre i kalendern.",
};

/// What a mail is written with.
struct Writer {
    texts: &'static Texts,
    language: names::Language,
}

impl Writer {
    fn day(&self, date: NaiveDate) -> String {
        format!(
            "{} {} {} {}",
            names::weekday(date, self.language),
            date.day(),
            names::month(date, self.language),
            date.year()
        )
    }

    fn start(&self, starts_at: DateTime<Tz>, all_day: bool) -> String {
        let time = match all_day {
            true => self.texts.all_day.to_string(),
            false => starts_at.format("%H:%M").to_string(),
        };
        format!("{} {time}", self.day(starts_at.date_naive()))
    }

    fn mark(&self, mark: Mark) -> &'static str {
        match mark {
            Mark::Clash => self.texts.clash,
            Mark::Tight => self.texts.tight,
            Mark::SameCup => self.texts.same_cup,
            Mark::NotFinal => self.texts.not_final,
        }
    }

    fn suggestion(&self, &Suggestion { date, from, to }: &Suggestion) -> String {
        let clock = |time: NaiveTime| time.format("%H:%M").to_string();
        let time = match (from, to) {
            (Some(from), Some(to)) => (self.texts.between)(&clock(from), &clock(to)),
            (Some(from), None) => (self.texts.gathering)(&clock(from)),
            (None, _) => self.texts.any_time.to_string(),
        };
        format!("{}, {time}", self.day(date))
    }

    fn filling(&self, filling: &Filling) -> String {
        let title = title(&filling.home, &filling.away, &filling.title);
        let from = match (filling.asked, filling.drafted) {
            (true, _) => format!(" ({})", self.texts.asked),
            (_, true) => format!(" ({})", self.texts.drafted),
            _ => String::new(),
        };
        format!(
            "{}: {}, {title}, {}{from}",
            self.mark(filling.mark),
            filling.team,
            self.start(filling.starts_at, filling.all_day)
        )
    }

    /// The team and the sides of a game.
    fn named(&self, game: &Listed) -> String {
        format!(
            "{}: {}",
            game.team,
            title(&game.home, &game.away, &game.title)
        )
    }

    /// A line that says when a game is, and where.
    fn at(&self, label: &str, starts_at: DateTime<Tz>, game: &Listed) -> String {
        let venue = match game.venue.is_empty() {
            true => String::new(),
            false => format!(", {}", game.venue),
        };
        format!("{label}: {}{venue}", self.start(starts_at, game.all_day))
    }

    /// The team and the sides of a game, then when and where it is.
    fn played(&self, game: &Listed) -> [String; 2] {
        [
            self.named(game),
            self.at(self.texts.now, game.starts_at, game),
        ]
    }

    /// The lines of one game and what is answered about it. A game that has
    /// not moved to its agreed time yet says both.
    fn answered(&self, of: &Answered) -> Vec<String> {
        let game = of.game;
        let mut lines = match of.agreed_at {
            // A removed game is at no time now, and moves to none
            _ if of.review == Some(Review::Gone) => vec![
                self.named(game),
                self.at(self.texts.was, game.starts_at, game),
            ],
            Some(agreed) => {
                let mut lines = vec![self.named(game)];
                if agreed != game.starts_at {
                    lines.push(self.at(self.texts.now, game.starts_at, game));
                }
                lines.push(self.at(self.texts.agreed, agreed, game));
                lines
            }
            None => Vec::from(self.played(game)),
        };
        if let Some(review) = of.review {
            let said = match (review, of.agreed_at) {
                (Review::Gone, _) => self.texts.gone,
                (Review::Moved, None) => self.texts.moved,
                (Review::Moved, Some(agreed)) if agreed == game.starts_at => {
                    self.texts.moved_as_agreed
                }
                (Review::Moved, Some(_)) => self.texts.moved_not_as_agreed,
            };
            lines.push(said.to_string());
        }
        if let Some(offer) = &of.offer {
            let offer = self.suggestion(offer);
            lines.push(format!("{}: {offer}", self.texts.new_suggestion));
        }
        if !of.comment.is_empty() {
            lines.push(format!("{}: {}", self.texts.comment, of.comment));
        }
        lines
    }

    /// The lines of one game.
    fn game(&self, of: &Game) -> Vec<String> {
        let game = of.game;
        let mut lines = Vec::from(self.played(game));

        let mut marked = clashes::marks(of.coming, of.teams, None, Utc::now(), of.margin);
        of.aside.take_from(&mut marked);
        if let Some(marked) = marked.get(&game.id) {
            lines.push(self.texts.clashes_today.to_string());
            for clash in &marked.clashes {
                if let Some(other) = of.coming.iter().find(|other| other.id == clash.with) {
                    let other_title = title(&other.home, &other.away, &other.title);
                    lines.push(format!(
                        "- {}: {}, {other_title}, {}",
                        self.mark(clash.mark),
                        other.team,
                        self.start(other.starts_at, other.all_day)
                    ));
                }
            }
        }

        lines.push(self.texts.suggested.to_string());
        for (number, (suggestion, verdict)) in (1..).zip(of.suggestions.iter().zip(of.verdicts)) {
            lines.push(format!("{number}. {}", self.suggestion(suggestion)));
            if verdict.colour == Colour::Orange {
                lines.push(format!("   {}", self.texts.little_room));
                lines.extend(
                    verdict
                        .games
                        .iter()
                        .map(|filling| format!("   - {}", self.filling(filling))),
                );
            }
        }
        if !of.comment.is_empty() {
            lines.push(format!("{}: {}", self.texts.comment, of.comment));
        }
        lines
    }
}

/// What is answered about one game.
pub struct Answered<'a> {
    pub game: &'a Listed,
    pub review: Option<Review>,
    pub state: &'a str,
    pub agreed_at: Option<DateTime<Tz>>,
    pub offer: Option<Suggestion>,
    /// The handler's.
    pub comment: &'a str,
}

/// The subject and text of the mail that tells a coach or a requester what is
/// answered about these games, the games grouped by state.
pub fn answers(ctx: &Ctx, games: &[&Answered]) -> (String, String) {
    let writer = Writer {
        texts: ctx.language().pick(&ENGLISH, &SWEDISH),
        language: names::in_force(ctx),
    };
    let texts = writer.texts;
    let groups = [
        // Without an answer it is sent only when its game has changed
        ("requested", texts.requested),
        ("accepted", texts.accepted),
        ("in_progress", texts.in_progress),
        ("declined", texts.declined),
    ];
    let mut parts = vec![texts.answers.to_string()];
    for (state, heading) in groups {
        let of_state: Vec<String> = games
            .iter()
            .filter(|game| game.state == state)
            .map(|game| writer.answered(game).join("\n"))
            .collect();
        if !of_state.is_empty() {
            parts.push(heading.to_string());
            parts.extend(of_state);
        }
    }
    parts.push(format!("{}\n{}", texts.answers_link, ctx.page_url(PAGE)));
    ((texts.answers_subject)(games.len()), parts.join("\n\n"))
}

/// A game is called by its sides, else by its title.
fn title(home: &Option<String>, away: &Option<String>, title: &str) -> String {
    match (home, away) {
        (Some(home), Some(away)) => format!("{home} – {away}"),
        _ => title.to_string(),
    }
}

/// The subject and text of the mail in which `requester` asks for new times of
/// these games.
pub fn write(ctx: &Ctx, requester: &str, games: &[Game]) -> (String, String) {
    let writer = Writer {
        texts: ctx.language().pick(&ENGLISH, &SWEDISH),
        language: names::in_force(ctx),
    };
    let texts = writer.texts;
    let mut parts = vec![(texts.asks)(requester)];
    parts.extend(games.iter().map(|game| writer.game(game).join("\n")));
    parts.push(format!("{}\n{}", texts.link, ctx.page_url(PAGE)));
    ((texts.subject)(games.len()), parts.join("\n\n"))
}

/// The subject and text of the mail that says that `requester` has taken back
/// the request for a new time of this game.
pub fn taken_back(ctx: &Ctx, requester: &str, game: &Listed) -> (String, String) {
    let writer = Writer {
        texts: ctx.language().pick(&ENGLISH, &SWEDISH),
        language: names::in_force(ctx),
    };
    let texts = writer.texts;
    let parts = [
        (texts.taken_back)(requester),
        writer.played(game).join("\n"),
        format!("{}\n{}", texts.link, ctx.page_url(PAGE)),
    ];
    (texts.taken_back_subject.to_string(), parts.join("\n\n"))
}
