//! Whether there is room for a game at a suggested time, by the rules of
//! [`crate::clashes`].

use std::collections::{BTreeMap, HashMap, HashSet};

use chrono::{DateTime, NaiveDateTime, NaiveTime, TimeDelta, TimeZone, Utc};
use chrono_tz::Tz;
use skali_module_api::serde::Serialize;
use tile_teams_api::Team;

use crate::aside::Aside;
use crate::clashes::{self, Mark};
use crate::events::Listed;
use crate::requests::Suggestion;
use crate::source::{Kind, Status};

/// How a suggestion came out, the best first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(crate = "skali_module_api::serde", rename_all = "lowercase")]
pub enum Colour {
    /// There is room without a clash.
    Green,
    /// There is room, but only tight or not final.
    Orange,
    /// There is no room.
    Red,
}

/// A game that fills a suggested time, or comes close to it.
#[derive(Debug, Clone, Serialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Filling {
    pub team: String,
    pub title: String,
    pub home: Option<String>,
    pub away: Option<String>,
    pub starts_at: DateTime<Tz>,
    pub all_day: bool,
    pub mark: Mark,
    /// Set where the time is not the game's own, but one a request has for it.
    pub asked: bool,
    /// Set where it is one of a draft that is being sent with this one.
    pub drafted: bool,
}

/// The answer to one suggestion.
#[derive(Debug, Serialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Verdict {
    pub colour: Colour,
    /// The games that fill a red one, or are close to an orange one.
    pub games: Vec<Filling>,
    /// The window does not hold the game, whatever else is on.
    pub too_short: bool,
}

/// What a sent request asks of its game.
pub enum Time {
    /// The suggested times, each busy until one of them is agreed to.
    Asked(Vec<Suggestion>),
    /// The suggested times of a draft that is sent with the one checked.
    Drafted(Vec<Suggestion>),
    /// The start that was agreed to.
    Agreed(DateTime<Tz>),
}

/// Where a time that a game takes comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Calendar,
    Request,
    Draft,
}

/// A request that is sent, or a draft that is being sent.
pub struct Sent {
    /// The game as it was asked for.
    pub game: Listed,
    pub time: Time,
}

/// What a suggestion is checked against.
pub struct Calendar<'a> {
    /// The coming matches that are not cancelled.
    pub coming: &'a [Listed],
    pub sent: &'a [Sent],
    /// As the requester's clash rules read them, with the own links.
    pub teams: &'a HashMap<String, Team>,
    pub timezone: Tz,
    /// Of the clash rules.
    pub margin: TimeDelta,
    /// The pairs that are set aside, by the ids of the games. They are left out
    /// only where the game is checked at its own time.
    pub aside: &'a Aside,
}

/// The other entries of an internal game: each of two of our teams has one, of
/// the same sides at the same time and place. A cup cannot be moved, so is none.
pub fn twins<'a>(game: &'a Listed, events: &'a [Listed]) -> impl Iterator<Item = &'a Listed> {
    let sides = |event: &Listed| Some((event.home.clone()?, event.away.clone()?));
    events.iter().filter(move |other| {
        other.id != game.id
            && other.kind == Kind::Match
            && other.team != game.team
            && other.starts_at == game.starts_at
            && other.venue == game.venue
            && sides(game).is_some()
            && sides(other) == sides(game)
    })
}

/// A time of a day in the club's timezone. A time that a change of the clock
/// skips is read as an hour later.
fn local(timezone: Tz, time: NaiveDateTime) -> DateTime<Tz> {
    [time, time + TimeDelta::hours(1)]
        .iter()
        .find_map(|time| timezone.from_local_datetime(time).earliest())
        .unwrap_or_else(|| timezone.from_utc_datetime(&time))
}

/// The game at another start, with its length and gathering as before.
fn moved_to(game: &Listed, starts_at: DateTime<Tz>) -> Listed {
    Listed {
        starts_at,
        ends_at: starts_at + (game.ends_at - game.starts_at),
        gathers_at: starts_at - (game.starts_at - game.gathers_at),
        ..copy(game)
    }
}

pub(crate) fn copy(game: &Listed) -> Listed {
    Listed {
        id: game.id,
        origin: game.origin.clone(),
        kind: Kind::Match,
        status: Status::Scheduled,
        team: game.team.clone(),
        home: game.home.clone(),
        away: game.away.clone(),
        series: game.series.clone(),
        maybe_game: false,
        marked: false,
        title: game.title.clone(),
        starts_at: game.starts_at,
        ends_at: game.ends_at,
        all_day: game.all_day,
        gathers_at: game.gathers_at,
        venue: game.venue.clone(),
    }
}

/// A sent request's claim on a time of `game`. With a window the whole of it is
/// busy. Without a time the event has no length, at the start of the day: it
/// overlaps no other, and counts for the rules of a day only.
fn claim(game: &Listed, suggestion: &Suggestion, timezone: Tz) -> Listed {
    let day_at = |time| local(timezone, suggestion.date.and_time(time));
    let (from, to) = match suggestion.from {
        Some(from) => {
            let from = day_at(from);
            let to = suggestion
                .to
                .map_or_else(|| from + (game.ends_at - game.gathers_at), day_at);
            (from, to)
        }
        None => (day_at(NaiveTime::MIN), day_at(NaiveTime::MIN)),
    };
    Listed {
        starts_at: from,
        gathers_at: from,
        ends_at: to,
        all_day: false,
        ..copy(game)
    }
}

/// The matches and cups a suggestion for `moved` meets: the coming ones and those the
/// sent requests claim, each with where it comes from.
fn others(moved: &[i64], calendar: &Calendar) -> Vec<(Listed, Source)> {
    let timezone = calendar.timezone;
    let mut others = Vec::new();
    // The games that have left their old time
    let mut agreed = HashSet::new();
    for sent in calendar.sent {
        if moved.contains(&sent.game.id) {
            continue;
        }
        // As the calendar has it now, with the other team of an internal game
        let now = calendar.coming.iter().find(|game| game.id == sent.game.id);
        let game = now.unwrap_or(&sent.game);
        let entries: Vec<&Listed> = std::iter::once(game)
            .chain(twins(game, calendar.coming))
            .collect();
        for entry in entries {
            match &sent.time {
                Time::Asked(suggestions) | Time::Drafted(suggestions) => {
                    let source = match sent.time {
                        Time::Drafted(_) => Source::Draft,
                        _ => Source::Request,
                    };
                    others.extend(
                        suggestions
                            .iter()
                            .map(|suggestion| (claim(entry, suggestion, timezone), source)),
                    );
                }
                Time::Agreed(at) => {
                    agreed.insert(entry.id);
                    others.push((moved_to(entry, *at), Source::Request));
                }
            }
        }
    }
    others.extend(
        calendar
            .coming
            .iter()
            .filter(|game| !moved.contains(&game.id) && !agreed.contains(&game.id))
            .map(|game| (copy(game), Source::Calendar)),
    );
    others
}

/// What one start of the game meets: for each game it is marked with, by its
/// place in `near`, the worst mark.
fn met(
    entries: &[Listed],
    near: &[(Listed, Source)],
    teams: &HashMap<String, Team>,
    checked: &HashSet<i64>,
    margin: TimeDelta,
    aside: Option<&Aside>,
) -> BTreeMap<usize, Mark> {
    // The rules know a game by its id: each gets one of its own, the moved
    // entries below zero
    let events: Vec<Listed> = entries
        .iter()
        .zip(1..)
        .map(|(entry, number)| Listed {
            id: -number,
            ..copy(entry)
        })
        .chain(near.iter().zip(0..).map(|((other, _), at)| Listed {
            id: at,
            ..copy(other)
        }))
        .collect();
    // The events are chosen already: none is over for the rules
    let marked = clashes::marks(
        &events,
        teams,
        Some(checked),
        DateTime::<Utc>::MIN_UTC,
        margin,
    );
    let mut met = BTreeMap::new();
    let ours = marked.iter().filter(|(&id, _)| id < 0);
    let clashes = ours.flat_map(|(&id, marked)| marked.clashes.iter().map(move |c| (id, c)));
    for (id, clash) in clashes {
        if let Ok(at) = usize::try_from(clash.with) {
            let moved = &entries[id.unsigned_abs() as usize - 1];
            if aside.is_some_and(|aside| aside.has(moved.id, near[at].0.id)) {
                continue;
            }
            let worst = met.entry(at).or_insert(clash.mark);
            *worst = clash.mark.max(*worst);
        }
    }
    met
}

fn filling((game, source): &(Listed, Source), mark: Mark) -> Filling {
    Filling {
        team: game.team.clone(),
        title: game.title.clone(),
        home: game.home.clone(),
        away: game.away.clone(),
        starts_at: game.starts_at,
        all_day: game.all_day,
        mark,
        asked: *source == Source::Request,
        drafted: *source == Source::Draft,
    }
}

/// Each game once: a request claims a time for each of its suggestions.
fn filled(near: &[(Listed, Source)], met: &BTreeMap<usize, Mark>) -> Vec<Filling> {
    let mut seen = HashSet::new();
    met.iter()
        .filter(|(&at, _)| seen.insert((near[at].0.id, near[at].0.team.clone())))
        .map(|(&at, &mark)| filling(&near[at], mark))
        .collect()
}

/// The starts to try between `open` and `last`, as gathering times: the ends of
/// the window, and where the mark against another game can change. Between two
/// of them nothing changes.
fn starts(
    open: DateTime<Tz>,
    last: DateTime<Tz>,
    length: TimeDelta,
    near: &[(Listed, Source)],
    margin: TimeDelta,
) -> Vec<DateTime<Tz>> {
    let mut starts = vec![open, last];
    for (other, _) in near {
        let busy_from = if other.all_day {
            other.starts_at
        } else {
            other.gathers_at
        };
        for margin in [TimeDelta::zero(), margin] {
            starts.push(other.ends_at + margin);
            starts.push(busy_from - length - margin);
        }
    }
    starts.retain(|start| (open..=last).contains(start));
    starts.sort();
    starts.dedup();
    starts
}

/// Whether there is room for `game` at the suggested time.
pub fn check(suggestion: &Suggestion, game: &Listed, calendar: &Calendar) -> Verdict {
    let timezone = calendar.timezone;
    let moved: Vec<&Listed> = std::iter::once(game)
        .chain(twins(game, calendar.coming))
        .collect();
    let ids: Vec<i64> = moved.iter().map(|entry| entry.id).collect();
    let checked: HashSet<i64> = moved
        .iter()
        .filter_map(|entry| calendar.teams.get(&entry.team))
        .flat_map(|team| &team.coaches)
        .filter_map(|coach| coach.user)
        .collect();
    let date = suggestion.date;
    // The rules reach no further than the days beside it
    let (before, after) = (date - TimeDelta::days(1), date + TimeDelta::days(1));
    let near: Vec<(Listed, Source)> = others(&ids, calendar)
        .into_iter()
        .filter(|(other, _)| {
            other.starts_at.date_naive() <= after && other.ends_at.date_naive() >= before
        })
        .collect();

    let midnight = local(timezone, date.and_time(NaiveTime::MIN));
    let gathering = game.starts_at - game.gathers_at;
    let length = game.ends_at - game.gathers_at;
    let starts = if game.all_day {
        // It has no time of its own to move within the day
        vec![midnight]
    } else {
        let at = |time| local(timezone, date.and_time(time));
        let open = suggestion.from.map_or(midnight, at);
        let close = match (suggestion.from, suggestion.to) {
            (_, Some(to)) => at(to),
            // The time alone is asked for
            (Some(_), None) => open + length,
            (None, None) => midnight + TimeDelta::days(1),
        };
        if close - open < length {
            return Verdict {
                colour: Colour::Red,
                games: Vec::new(),
                too_short: true,
            };
        }
        let last = close - length;
        let mut starts = starts(open, last, length, &near, calendar.margin);
        // Where its own set-aside pairs are left out
        if (open..=last).contains(&game.gathers_at) {
            starts.push(game.gathers_at);
        }
        starts
    };

    let mut best: Option<BTreeMap<usize, Mark>> = None;
    let mut filling = BTreeMap::new();
    for start in starts {
        let entries: Vec<Listed> = moved
            .iter()
            .map(|entry| {
                let start = if game.all_day {
                    start
                } else {
                    start + gathering
                };
                moved_to(entry, start)
            })
            .collect();
        // A set-aside is of the game's own time: a new time lapses it
        let own = entries[0].starts_at == game.starts_at;
        let met = met(
            &entries,
            &near,
            calendar.teams,
            &checked,
            calendar.margin,
            own.then_some(calendar.aside),
        );
        if met.values().any(|&mark| mark == Mark::Clash) {
            filling.extend(met.into_iter().filter(|&(_, mark)| mark == Mark::Clash));
        } else if best.as_ref().is_none_or(|best| met.len() < best.len()) {
            best = Some(met);
        }
    }
    let (colour, met) = match best {
        Some(met) if met.is_empty() => (Colour::Green, met),
        Some(met) => (Colour::Orange, met),
        None => (Colour::Red, filling),
    };
    Verdict {
        colour,
        games: filled(&near, &met),
        too_short: false,
    }
}

#[cfg(test)]
mod tests {
    use chrono::NaiveDate;
    use chrono_tz::Europe::Stockholm;
    use tile_teams_api::Coach;

    use super::*;

    fn at(day: u32, hour: u32, minute: u32) -> DateTime<Tz> {
        Stockholm
            .with_ymd_and_hms(2098, 8, day, hour, minute, 0)
            .unwrap()
    }

    /// An hour's match of `team`, gathering half an hour before it starts.
    fn game(id: i64, team: &str, day: u32, hour: u32, venue: &str) -> Listed {
        Listed {
            id,
            origin: "manual".into(),
            kind: Kind::Match,
            status: Status::Scheduled,
            team: team.into(),
            home: None,
            away: None,
            series: None,
            maybe_game: false,
            marked: false,
            title: "A game".into(),
            starts_at: at(day, hour, 0),
            ends_at: at(day, hour + 1, 0),
            all_day: false,
            gathers_at: at(day, hour - 1, 30),
            venue: venue.into(),
        }
    }

    /// Kim, one user, coaches F11 and P12; Bo coaches P9 and P7.
    fn teams() -> HashMap<String, Team> {
        [
            ("F11", 1, "Kim", 1),
            ("P12", 2, "Kim", 1),
            ("P9", 3, "Bo", 2),
            ("P7", 4, "Bo", 2),
        ]
        .into_iter()
        .map(|(name, id, coach, user)| {
            let coach = Coach {
                name: coach.into(),
                user: Some(user),
            };
            let team = Team {
                id,
                name: name.into(),
                group: String::new(),
                coaches: vec![coach],
            };
            (name.to_string(), team)
        })
        .collect()
    }

    /// The F11 game that is to be moved, on 1 August. It takes an hour and a
    /// half with its gathering.
    fn moved() -> Listed {
        game(1, "F11", 1, 10, "North Hall")
    }

    fn time((hour, minute): (u32, u32)) -> NaiveTime {
        NaiveTime::from_hms_opt(hour, minute, 0).unwrap()
    }

    fn on(day: u32, from: Option<(u32, u32)>, to: Option<(u32, u32)>) -> Suggestion {
        Suggestion {
            date: NaiveDate::from_ymd_opt(2098, 8, day).unwrap(),
            from: from.map(time),
            to: to.map(time),
        }
    }

    fn window(from: u32, to: u32) -> Suggestion {
        on(10, Some((from, 0)), Some((to, 0)))
    }

    fn no_time() -> Suggestion {
        on(10, None, None)
    }

    fn verdict(suggestion: Suggestion, coming: &[Listed], sent: &[Sent]) -> Verdict {
        let teams = teams();
        let calendar = Calendar {
            coming,
            sent,
            teams: &teams,
            timezone: Stockholm,
            margin: clashes::MARGIN,
            aside: &Aside::default(),
        };
        check(&suggestion, &moved(), &calendar)
    }

    /// The colour, and each named game with its mark.
    fn found(
        suggestion: Suggestion,
        coming: &[Listed],
        sent: &[Sent],
    ) -> (Colour, Vec<(String, Mark)>) {
        let verdict = verdict(suggestion, coming, sent);
        let games = verdict
            .games
            .into_iter()
            .map(|game| (game.team, game.mark))
            .collect();
        (verdict.colour, games)
    }

    fn green() -> (Colour, Vec<(String, Mark)>) {
        (Colour::Green, Vec::new())
    }

    fn red(team: &str) -> (Colour, Vec<(String, Mark)>) {
        (Colour::Red, vec![(team.to_string(), Mark::Clash)])
    }

    #[test]
    fn a_window_with_room_is_green() {
        let coming = [moved(), game(2, "P12", 10, 18, "South Hall")];
        assert_eq!(found(window(10, 14), &coming, &[]), green());
    }

    #[test]
    fn the_game_itself_and_other_coaches_games_fill_nothing() {
        let coming = [moved(), game(2, "P9", 10, 11, "South Hall")];
        assert_eq!(found(window(10, 14), &coming, &[]), green());
        let own_time = on(1, Some((9, 30)), Some((11, 0)));
        assert_eq!(found(own_time, &coming, &[]), green());
    }

    #[test]
    fn a_window_without_room_is_red_and_names_the_games_that_fill_it() {
        let coming = [game(2, "P12", 10, 11, "South Hall")];
        assert_eq!(found(window(10, 12), &coming, &[]), red("P12"));
    }

    #[test]
    fn a_window_with_only_tight_room_is_orange() {
        // P12 gathers at 11:30, just as the moved game is over
        let coming = [game(2, "P12", 10, 12, "South Hall")];
        assert_eq!(
            found(on(10, Some((10, 0)), Some((11, 30))), &coming, &[]),
            (Colour::Orange, vec![("P12".to_string(), Mark::Tight)])
        );
    }

    #[test]
    fn a_window_too_short_for_the_game_is_red() {
        let verdict = verdict(window(10, 11), &[], &[]);
        assert_eq!((verdict.colour, verdict.too_short), (Colour::Red, true));
    }

    #[test]
    fn a_time_alone_is_the_time_the_game_gathers() {
        // P12 gathers at 11:30
        let coming = [game(2, "P12", 10, 12, "North Hall")];
        let alone = |from| found(on(10, Some(from), None), &coming, &[]).0;
        assert_eq!(
            (alone((10, 0)), alone((10, 30))),
            (Colour::Green, Colour::Red)
        );
    }

    #[test]
    fn without_a_time_the_day_rules_are_checked() {
        let coming = [game(2, "P12", 10, 12, "South Hall")];
        assert_eq!(found(no_time(), &coming, &[]), green());
        // One team in two halls on a day
        let coming = [game(2, "F11", 10, 18, "South Hall")];
        assert_eq!(found(no_time(), &coming, &[]), red("F11"));
    }

    fn asked(team: &str, suggestion: Suggestion) -> [Sent; 1] {
        [Sent {
            game: game(2, team, 5, 10, "South Hall"),
            time: Time::Asked(vec![suggestion]),
        }]
    }

    #[test]
    fn a_sent_request_with_a_window_is_busy_for_the_whole_of_it() {
        let sent = asked("P12", window(10, 15));
        assert_eq!(found(window(12, 14), &[], &sent), red("P12"));
        assert!(verdict(window(12, 14), &[], &sent).games[0].asked);
    }

    #[test]
    fn a_sent_request_without_a_time_counts_for_the_day_rules_only() {
        let sent = asked("P12", no_time());
        assert_eq!(found(window(10, 14), &[], &sent), green());
        let sent = asked("F11", no_time());
        assert_eq!(found(window(10, 14), &[], &sent), red("F11"));
    }

    #[test]
    fn of_an_accepted_request_only_the_agreed_time_counts() {
        let other = || game(2, "P12", 5, 10, "South Hall");
        let coming = [other()];
        let sent = [Sent {
            game: other(),
            time: Time::Agreed(at(10, 16, 0)),
        }];
        // Its old time on 5 August is free, and the agreed time is taken
        let old = on(5, Some((9, 30)), Some((11, 0)));
        assert_eq!(found(old, &coming, &sent), green());
        assert_eq!(found(window(15, 17), &coming, &sent), red("P12"));
    }

    #[test]
    fn a_request_for_the_game_itself_does_not_count() {
        let sent = [Sent {
            game: moved(),
            time: Time::Asked(vec![window(10, 14)]),
        }];
        assert_eq!(found(window(10, 14), &[], &sent), green());
    }

    #[test]
    fn both_teams_of_an_internal_game_move_and_have_their_coaches_checked() {
        let sides = |id, team: &str| Listed {
            id,
            team: team.into(),
            home: Some("Club F11".into()),
            away: Some("Club P9".into()),
            ..moved()
        };
        // Bo, who coaches P9, also coaches P7
        let coming = [
            sides(1, "F11"),
            sides(3, "P9"),
            game(2, "P7", 10, 11, "South Hall"),
        ];
        let teams = teams();
        let calendar = Calendar {
            coming: &coming,
            sent: &[],
            teams: &teams,
            timezone: Stockholm,
            margin: clashes::MARGIN,
            aside: &Aside::default(),
        };
        let verdict = check(&window(10, 12), &coming[0], &calendar);
        let named: Vec<_> = verdict
            .games
            .iter()
            .map(|game| game.team.as_str())
            .collect();
        assert_eq!((verdict.colour, named), (Colour::Red, vec!["P7"]));
    }
}
