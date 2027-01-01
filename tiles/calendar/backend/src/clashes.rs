//! The clash rules: which coming matches and cups a coach cannot be at.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use chrono::{DateTime, NaiveDate, TimeDelta, Utc};
use chrono_tz::Tz;
use skali_module_api::serde::Serialize;
use skali_module_api::{DisplayNames, UserId};
use tile_teams_api::Team;

use crate::events::Listed;
use crate::source::{Kind, Status};

/// How bad a clash is, the mildest first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(crate = "skali_module_api::serde", rename_all = "kebab-case")]
pub enum Mark {
    /// A clash with a match that has no venue, whose time is likely not final
    NotFinal,
    /// Two cups in one town that overlap: the coach can likely be at both
    SameCup,
    Tight,
    Clash,
}

/// One clash of a game.
#[derive(Debug, Serialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Clash {
    /// The other game.
    pub with: i64,
    pub mark: Mark,
    /// The coaches the two games share.
    pub coaches: Vec<String>,
    /// Whether the reader may set it aside.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub may_set_aside: bool,
}

/// A game that clashes.
#[derive(Debug, Serialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Marked {
    /// The worst of its clashes.
    #[serde(rename = "clash")]
    pub mark: Mark,
    pub clashes: Vec<Clash>,
}

/// Less than this between one game's end and the next's gathering is tight,
/// until an admin sets another margin.
pub const MARGIN: TimeDelta = TimeDelta::minutes(30);

/// A coach as one picks them.
#[derive(Debug, Serialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Person {
    /// Theirs alone: where others have it too, with their teams after it.
    pub name: String,
    /// The calendar's names of the teams they coach.
    pub teams: BTreeSet<String>,
    /// The users the clash rules know them by; none while unlinked.
    #[serde(skip)]
    pub users: HashSet<UserId>,
}

/// What tells two coaches apart: the linked user, else the team and the name.
type Identity<'a> = (Option<UserId>, i64, &'a str);

/// What one person is called, and the teams they coach.
type Coached<'a> = (&'a str, BTreeSet<String>);

/// Every coach of the calendar's paired `teams`, by name. One person is one
/// linked user, called by their name in `users`; a coach linked to none is one
/// person for each team.
pub fn people(teams: &HashMap<String, Team>, users: &DisplayNames) -> Vec<Person> {
    let mut known: BTreeMap<Identity, Coached> = BTreeMap::new();
    for (calendar, team) in teams {
        for coach in &team.coaches {
            let key = match coach.user {
                Some(user) => (Some(user), 0, ""),
                None => (None, team.id, coach.name.as_str()),
            };
            let name = coach.user.and_then(|user| users.get(&user));
            let (_, coached) = known
                .entry(key)
                .or_insert_with(|| (name.unwrap_or(&coach.name), BTreeSet::new()));
            coached.insert(calendar.clone());
        }
    }
    let known: Vec<_> = known
        .into_iter()
        .map(|((user, ..), (name, coached))| (name, user, coached))
        .collect();
    let mut people: BTreeMap<String, Person> = BTreeMap::new();
    for (name, user, coached) in &known {
        let others = known.iter().map(|(other, ..)| compared(other));
        let shared = others.filter(|other| *other == compared(name)).count() > 1;
        let label = if shared {
            let teams: Vec<_> = coached.iter().map(String::as_str).collect();
            format!("{name} ({})", teams.join(", "))
        } else {
            name.to_string()
        };
        let person = people.entry(label.clone()).or_insert_with(|| Person {
            name: label,
            teams: BTreeSet::new(),
            users: HashSet::new(),
        });
        person.teams.extend(coached.iter().cloned());
        person.users.extend(user);
    }
    people.into_values().collect()
}

/// Which team a game is of: that of `teams`, else the calendar's own name.
#[derive(PartialEq, Eq, Hash)]
pub(crate) enum Side {
    Team(i64),
    Named(String),
}

/// What the rules read of a coming game.
pub(crate) struct Game<'a> {
    pub(crate) id: i64,
    pub(crate) side: Side,
    /// Each coach of the team that is linked to a user, with the name shown.
    coaches: Vec<(UserId, &'a str)>,
    busy_from: DateTime<Tz>,
    busy_to: DateTime<Tz>,
    pub(crate) first_day: NaiveDate,
    pub(crate) last_day: NaiveDate,
    /// Empty when none is written.
    pub(crate) hall: String,
    /// The town of a cup's venue; none for a match.
    cup_town: Option<String>,
    /// Under this between the two, they are tight.
    margin: TimeDelta,
    /// The games that this one is set aside with, which group mode reads.
    pub(crate) aside: Vec<i64>,
}

impl Game<'_> {
    /// Whether the two are set aside, and so count for nobody.
    pub(crate) fn set_aside(&self, other: &Game) -> bool {
        self.aside.contains(&other.id)
    }

    pub(crate) fn on(&self, day: NaiveDate) -> bool {
        (self.first_day..=self.last_day).contains(&day)
    }

    fn coached_by(&self, user: UserId) -> bool {
        self.coaches.iter().any(|&(coach, _)| coach == user)
    }

    /// Whether the two are in other halls: not known where one has no venue.
    fn halls(&self, other: &Game) -> Halls {
        if self.hall.is_empty() || other.hall.is_empty() {
            Halls::Unknown
        } else if self.hall == other.hall {
            Halls::Same
        } else {
            Halls::Other
        }
    }
}

/// How the halls of two games compare.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Halls {
    Same,
    Other,
    Unknown,
}

/// The mark of a rule that needs two halls: none in one hall, and not final
/// where a hall is not known.
fn by_halls(halls: Halls, mark: Mark) -> Option<Mark> {
    match halls {
        Halls::Same => None,
        Halls::Other => Some(mark),
        Halls::Unknown => Some(Mark::NotFinal),
    }
}

/// What two venues, teams or coach names are compared by: without case and
/// spaces.
fn compared(text: &str) -> String {
    text.split_whitespace()
        .flat_map(str::chars)
        .flat_map(char::to_lowercase)
        .collect()
}

/// The town of a venue: the part after the last comma, or the whole venue where
/// there is none.
fn town(venue: &str) -> String {
    let mut parts = venue.rsplit(',').map(compared);
    parts.find(|part| !part.is_empty()).unwrap_or_default()
}

/// The clash of two games by their times, for a coach they share, and, for one
/// team, by their halls. Between halls, one team's games go by the day alone.
fn between(one: &Game, other: &Game) -> Option<Mark> {
    let shared = one
        .coaches
        .iter()
        .any(|&(coach, _)| other.coached_by(coach));
    let times = by_times(one, other).filter(|_| shared);
    if one.side != other.side {
        return times;
    }
    let same_day = one.first_day <= other.last_day && other.first_day <= one.last_day;
    let halls = by_halls(one.halls(other), Mark::Clash).filter(|_| same_day);
    halls.max(times.filter(|_| overlap(one, other)))
}

/// Whether the busy times of the two overlap.
pub(crate) fn overlap(one: &Game, other: &Game) -> bool {
    one.busy_from < other.busy_to && other.busy_from < one.busy_to
}

/// The clash of two teams' games by their times, whoever coaches them.
pub(crate) fn by_times(one: &Game, other: &Game) -> Option<Mark> {
    if overlap(one, other) {
        let mark = if one.hall.is_empty() || other.hall.is_empty() {
            Mark::NotFinal
        } else if one.cup_town.is_some() && one.cup_town == other.cup_town {
            Mark::SameCup
        } else {
            Mark::Clash
        };
        return Some(mark);
    }
    let gap = (other.busy_from - one.busy_to).max(one.busy_from - other.busy_to);
    by_halls(one.halls(other), Mark::Tight).filter(|_| gap < one.margin)
}

/// The coming matches and cups that are not cancelled, the earliest first. A coach is
/// one person by the user linked to it, and a coach without one has no clashes.
pub(crate) fn coming<'a>(
    events: &[Listed],
    teams: &'a HashMap<String, Team>,
    checked: Option<&HashSet<UserId>>,
    now: DateTime<Utc>,
    margin: TimeDelta,
) -> Vec<Game<'a>> {
    let mut games: Vec<_> = events
        .iter()
        .filter(|event| matches!(event.kind, Kind::Match | Kind::Cup))
        .filter(|event| event.status == Status::Scheduled && !event.team.is_empty())
        .filter(|event| event.ends_at > now)
        .map(|event| {
            let team = teams.get(&event.team);
            let last = event.ends_at - TimeDelta::microseconds(1);
            Game {
                id: event.id,
                side: team.map_or_else(
                    || Side::Named(compared(&event.team)),
                    |team| Side::Team(team.id),
                ),
                coaches: team
                    .into_iter()
                    .flat_map(|team| &team.coaches)
                    .filter_map(|coach| Some((coach.user?, coach.name.as_str())))
                    .filter(|(user, _)| checked.is_none_or(|checked| checked.contains(user)))
                    .collect(),
                busy_from: if event.all_day {
                    event.starts_at
                } else {
                    event.gathers_at
                },
                busy_to: event.ends_at,
                first_day: event.starts_at.date_naive(),
                last_day: last.max(event.starts_at).date_naive(),
                hall: compared(&event.venue),
                cup_town: (event.kind == Kind::Cup).then(|| town(&event.venue)),
                margin,
                aside: Vec::new(),
            }
        })
        .collect();
    games.sort_by_key(|game| (game.busy_from, game.id));
    games
}

/// Each change of hall between two teams' games, of a day on which one coach's
/// games are in three halls or more, with its mark. A game without a venue may
/// be in another hall: where the day has three only with it, it is not final.
/// Indexes into `games`.
fn changes_of_hall(games: &[Game]) -> Vec<((usize, usize), Mark)> {
    let mut days: HashMap<(UserId, NaiveDate), Vec<usize>> = HashMap::new();
    for (index, game) in games.iter().enumerate() {
        for day in game.first_day.iter_days() {
            if !game.on(day) {
                break;
            }
            for &(user, _) in &game.coaches {
                days.entry((user, day)).or_default().push(index);
            }
        }
    }
    let mut changes = Vec::new();
    for of_day in days.values() {
        let known: HashSet<&str> = of_day
            .iter()
            .map(|&i| games[i].hall.as_str())
            .filter(|hall| !hall.is_empty())
            .collect();
        let unknown = of_day.iter().filter(|&&i| games[i].hall.is_empty()).count();
        if known.len() + unknown < 3 {
            continue;
        }
        let mark = if known.len() >= 3 {
            Mark::Clash
        } else {
            Mark::NotFinal
        };
        for pair in of_day.windows(2) {
            let (one, other) = (&games[pair[0]], &games[pair[1]]);
            if one.side != other.side {
                if let Some(mark) = by_halls(one.halls(other), mark) {
                    changes.push(((pair[0], pair[1]), mark));
                }
            }
        }
    }
    changes
}

/// The coming matches and cups among `events` on a day on which their team, or one of
/// their `checked` coaches (every coach when none), has games in other halls.
/// One without a venue is in no known hall.
pub fn other_halls(
    events: &[Listed],
    teams: &HashMap<String, Team>,
    checked: Option<&HashSet<UserId>>,
    now: DateTime<Utc>,
) -> HashSet<i64> {
    /// Whose day it is.
    #[derive(Clone, Copy, PartialEq, Eq, Hash)]
    enum Whose<'a> {
        Team(&'a Side),
        Coach(UserId),
    }
    // Halls alone: no margin counts
    let games = coming(events, teams, checked, now, TimeDelta::zero());
    let mut days: HashMap<(Whose, NaiveDate), Vec<&Game>> = HashMap::new();
    for game in games.iter().filter(|game| !game.hall.is_empty()) {
        let coaches = game.coaches.iter().map(|&(user, _)| Whose::Coach(user));
        for whose in coaches.chain([Whose::Team(&game.side)]) {
            let day_of = game.first_day.iter_days().take_while(|&day| game.on(day));
            for day in day_of {
                days.entry((whose, day)).or_default().push(game);
            }
        }
    }
    days.into_values()
        .filter(|of_day| of_day.iter().any(|game| game.hall != of_day[0].hall))
        .flatten()
        .map(|game| game.id)
        .collect()
}

/// The games among `events` that clash, by their id. `teams` is the team of
/// `teams` that each paired team of the calendar is, by the calendar's name.
/// The rules of a coach go by the `checked` ones only, or by every one.
pub fn marks(
    events: &[Listed],
    teams: &HashMap<String, Team>,
    checked: Option<&HashSet<UserId>>,
    now: DateTime<Utc>,
    margin: TimeDelta,
) -> BTreeMap<i64, Marked> {
    let games = coming(events, teams, checked, now, margin);
    // By the two games' indexes, so that each pair is marked once
    let mut pairs = BTreeMap::new();
    for (index, one) in games.iter().enumerate() {
        for (later, other) in games.iter().enumerate().skip(index + 1) {
            if let Some(mark) = between(one, other) {
                pairs.insert((index, later), mark);
            }
        }
    }
    for (pair, mark) in changes_of_hall(&games) {
        // The worst mark wins, so a tight pair becomes a clash
        let worst = pairs.get(&pair).map_or(mark, |&had: &Mark| had.max(mark));
        pairs.insert(pair, worst);
    }
    let mut marked: BTreeMap<i64, Marked> = BTreeMap::new();
    for ((one, other), mark) in pairs {
        for (of, with) in [(one, other), (other, one)] {
            let game = marked.entry(games[of].id).or_insert_with(|| Marked {
                mark,
                clashes: Vec::new(),
            });
            game.mark = game.mark.max(mark);
            let shared = games[of].coaches.iter();
            game.clashes.push(Clash {
                with: games[with].id,
                mark,
                coaches: shared
                    .filter(|&&(coach, _)| games[with].coached_by(coach))
                    .map(|(_, name)| name.to_string())
                    .collect(),
                may_set_aside: false,
            });
        }
    }
    marked
}

#[cfg(test)]
mod tests {
    use chrono::TimeZone;
    use chrono_tz::Europe::Stockholm;

    use tile_teams_api::Coach;

    use super::*;

    /// A match of `team` in `venue` on a day of August 2098, gathering half an
    /// hour before it starts.
    fn game(
        id: i64,
        team: &str,
        day: u32,
        from: (u32, u32),
        to: (u32, u32),
        venue: &str,
    ) -> Listed {
        let at = |(hour, minute)| {
            Stockholm
                .with_ymd_and_hms(2098, 8, day, hour, minute, 0)
                .unwrap()
        };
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
            starts_at: at(from),
            ends_at: at(to),
            all_day: false,
            gathers_at: at(from) - chrono::Duration::minutes(30),
            venue: venue.into(),
        }
    }

    /// The same entry as a cup.
    fn cup(mut game: Listed) -> Listed {
        game.kind = Kind::Cup;
        game
    }

    fn all_day(mut game: Listed) -> Listed {
        game.all_day = true;
        game.gathers_at = game.starts_at;
        game
    }

    /// Kim coaches P12 and F11, Bo coaches P9 and F11, P7 has Ann. Each is
    /// linked to a user of their own.
    fn teams() -> HashMap<String, Team> {
        [
            ("P12", 1, &["Kim"][..]),
            ("F11", 2, &["Kim", "Bo"]),
            ("P9", 3, &["Bo"]),
            ("P7", 4, &["Ann"]),
        ]
        .into_iter()
        .map(|(name, id, coaches)| (name.to_string(), team(name, id, coaches)))
        .collect()
    }

    fn team(name: &str, id: i64, coaches: &[&str]) -> Team {
        Team {
            id,
            name: name.into(),
            group: String::new(),
            coaches: coaches
                .iter()
                .map(|coach| Coach {
                    name: coach.to_string(),
                    user: ["Kim", "Bo", "Ann"]
                        .iter()
                        .position(|known| known == coach)
                        .map(|at| at as UserId + 1),
                })
                .collect(),
        }
    }

    fn found(events: &[Listed], teams: &HashMap<String, Team>) -> Vec<(i64, Mark)> {
        let now = Stockholm.with_ymd_and_hms(2098, 8, 1, 0, 0, 0).unwrap();
        marks(events, teams, None, now.to_utc(), MARGIN)
            .into_iter()
            .map(|(id, marked)| (id, marked.mark))
            .collect()
    }

    /// What a case is called, its events, and the marks of those that clash.
    type Case = (&'static str, Vec<Listed>, Vec<(i64, Mark)>);

    #[test]
    fn each_rule_marks_its_games_and_no_others() {
        use Mark::{Clash, NotFinal, SameCup, Tight};
        let both = |mark| vec![(1, mark), (2, mark)];
        let p12 = |from, to| game(1, "P12", 10, from, to, "North Hall");
        let f11 = |from, to, venue| game(2, "F11", 10, from, to, venue);
        let ten = || p12((10, 0), (11, 0));
        let cases: Vec<Case> = vec![
            (
                "busy from gathering: the next gathers before the first ends",
                vec![ten(), f11((11, 15), (12, 0), "North Hall")],
                both(Clash),
            ),
            (
                "gathering as the other ends, in the same hall",
                vec![ten(), f11((11, 30), (12, 0), "North Hall")],
                vec![],
            ),
            (
                "no shared coach",
                vec![ten(), game(2, "P9", 10, (10, 0), (11, 0), "South Hall")],
                vec![],
            ),
            (
                "an unpaired team",
                vec![ten(), game(2, "P5", 10, (10, 0), (11, 0), "South Hall")],
                vec![],
            ),
            (
                "tight: 29 minutes to the gathering in another hall",
                vec![ten(), f11((11, 59), (13, 0), "South Hall")],
                both(Tight),
            ),
            (
                "30 minutes are enough",
                vec![ten(), f11((12, 0), (13, 0), "South Hall")],
                vec![],
            ),
            (
                "halls are compared without case and spaces",
                vec![ten(), f11((11, 30), (12, 0), "northhall ")],
                vec![],
            ),
            (
                "two games of one team that overlap in one hall",
                vec![ten(), game(2, "P12", 10, (10, 0), (11, 0), "North Hall")],
                both(Clash),
            ),
            (
                "two cups of one team that overlap in one hall",
                vec![
                    cup(ten()),
                    cup(game(2, "P12", 10, (10, 0), (11, 0), "North Hall")),
                ],
                both(SameCup),
            ),
            (
                "two overlapping games of one unpaired team have no coach",
                vec![
                    game(1, "P5", 10, (10, 0), (11, 0), "North Hall"),
                    game(2, "P5", 10, (10, 0), (11, 0), "North Hall"),
                ],
                vec![],
            ),
            (
                "one team in two halls on a day",
                vec![ten(), game(2, "P12", 10, (17, 0), (18, 0), "South Hall")],
                both(Clash),
            ),
            (
                "one team in two halls on two days",
                vec![ten(), game(2, "P12", 11, (17, 0), (18, 0), "South Hall")],
                vec![],
            ),
            (
                "one coach in two halls on a day",
                vec![ten(), f11((17, 0), (18, 0), "South Hall")],
                vec![],
            ),
            (
                "three halls in a day: each change of hall",
                vec![
                    game(1, "P12", 10, (9, 0), (10, 0), "North Hall"),
                    game(2, "F11", 10, (12, 0), (13, 0), "South Hall"),
                    game(3, "P12", 10, (15, 0), (16, 0), "West Hall"),
                ],
                vec![(1, Clash), (2, Clash), (3, Clash)],
            ),
            (
                "three halls, but no change between the last two",
                vec![
                    game(1, "P12", 10, (9, 0), (10, 0), "North Hall"),
                    game(2, "F11", 10, (12, 0), (13, 0), "South Hall"),
                    game(3, "F11", 10, (15, 0), (16, 0), "South Hall"),
                ],
                vec![],
            ),
            (
                "the worst mark: tight with one game, a clash with another",
                vec![
                    ten(),
                    f11((11, 45), (13, 0), "South Hall"),
                    game(3, "P12", 10, (12, 30), (13, 30), "North Hall"),
                ],
                vec![(1, Tight), (2, Clash), (3, Clash)],
            ),
            (
                "three halls in a day raise a tight change of hall to a clash",
                vec![
                    game(1, "P12", 10, (9, 0), (10, 0), "North Hall"),
                    game(2, "F11", 10, (10, 45), (11, 30), "South Hall"),
                    game(3, "F11", 10, (15, 0), (16, 0), "West Hall"),
                ],
                vec![(1, Clash), (2, Clash), (3, Clash)],
            ),
            (
                "not final: an overlap with a match without a venue",
                vec![ten(), f11((10, 0), (11, 0), "")],
                both(NotFinal),
            ),
            (
                "not final: tight, but one match has no venue",
                vec![ten(), f11((11, 59), (13, 0), "")],
                both(NotFinal),
            ),
            (
                "not final: one team on a day, once without a venue",
                vec![ten(), game(2, "P12", 10, (17, 0), (18, 0), "")],
                both(NotFinal),
            ),
            (
                "not final: three halls in a day only with a match without a venue",
                vec![
                    game(1, "P12", 10, (9, 0), (10, 0), "North Hall"),
                    game(2, "F11", 10, (12, 0), (13, 0), "South Hall"),
                    game(3, "F11", 10, (15, 0), (16, 0), ""),
                ],
                vec![(1, NotFinal), (2, NotFinal), (3, NotFinal)],
            ),
            (
                "a clash outweighs not final",
                vec![
                    ten(),
                    f11((10, 0), (11, 0), "South Hall"),
                    game(3, "P12", 10, (17, 0), (18, 0), ""),
                ],
                vec![(1, Clash), (2, Clash), (3, NotFinal)],
            ),
            (
                "an all-day event is busy from start to end, not from gathering",
                vec![
                    all_day(p12((0, 0), (23, 59))),
                    f11((0, 15), (1, 0), "South Hall"),
                ],
                both(Clash),
            ),
            (
                "a cup and a match that overlap, also in one town",
                vec![
                    cup(p12((10, 0), (11, 0))),
                    f11((10, 0), (11, 0), "North Hall"),
                ],
                both(Clash),
            ),
            (
                "a cup is tight as a match is",
                vec![ten(), cup(f11((11, 59), (13, 0), "South Hall"))],
                both(Tight),
            ),
            (
                "one team in two halls on a day, one of them a cup",
                vec![
                    ten(),
                    cup(game(2, "P12", 10, (17, 0), (18, 0), "South Hall")),
                ],
                both(Clash),
            ),
            (
                "three halls in a day, cups among them",
                vec![
                    cup(game(1, "P12", 10, (9, 0), (10, 0), "North Hall")),
                    cup(game(2, "F11", 10, (12, 0), (13, 0), "South Hall")),
                    game(3, "P12", 10, (15, 0), (16, 0), "West Hall"),
                ],
                vec![(1, Clash), (2, Clash), (3, Clash)],
            ),
            (
                "not final: two cups without venues that overlap",
                vec![
                    cup(game(1, "P12", 10, (10, 0), (11, 0), "")),
                    cup(f11((10, 0), (11, 0), "")),
                ],
                both(NotFinal),
            ),
            (
                "same cup: halls of one town, written otherwise",
                vec![
                    cup(game(
                        1,
                        "P12",
                        10,
                        (10, 0),
                        (11, 0),
                        "North Hall, Lake Town",
                    )),
                    cup(f11((10, 0), (11, 0), "South Hall, A Road,laketown ")),
                ],
                both(SameCup),
            ),
            (
                "same cup: one venue without a comma",
                vec![
                    cup(p12((10, 0), (11, 0))),
                    cup(f11((10, 0), (11, 0), "north hall")),
                ],
                both(SameCup),
            ),
            (
                "two cups that overlap in two towns",
                vec![
                    cup(game(
                        1,
                        "P12",
                        10,
                        (10, 0),
                        (11, 0),
                        "North Hall, Lake Town",
                    )),
                    cup(f11((10, 0), (11, 0), "North Hall, Hill Town")),
                ],
                both(Clash),
            ),
            (
                "cups of one town that do not overlap are tight",
                vec![
                    cup(game(
                        1,
                        "P12",
                        10,
                        (10, 0),
                        (11, 0),
                        "North Hall, Lake Town",
                    )),
                    cup(f11((11, 59), (13, 0), "South Hall, Lake Town")),
                ],
                both(Tight),
            ),
            (
                "the worst mark: tight outweighs same cup",
                vec![
                    cup(game(
                        1,
                        "P12",
                        10,
                        (10, 0),
                        (11, 0),
                        "North Hall, Lake Town",
                    )),
                    cup(f11((10, 0), (11, 0), "North Hall, Lake Town")),
                    game(3, "P9", 10, (11, 45), (13, 0), "South Hall"),
                ],
                vec![(1, SameCup), (2, Tight), (3, Tight)],
            ),
            (
                "the worst mark: same cup outweighs not final",
                vec![
                    cup(ten()),
                    cup(f11((10, 0), (11, 0), "North Hall")),
                    game(3, "P12", 10, (17, 0), (18, 0), ""),
                ],
                vec![(1, SameCup), (2, SameCup), (3, NotFinal)],
            ),
        ];
        let got: Vec<_> = cases
            .iter()
            .map(|(name, events, _)| (*name, found(events, &teams())))
            .collect();
        let expected: Vec<_> = cases
            .into_iter()
            .map(|(name, _, expected)| (name, expected))
            .collect();
        assert_eq!(got, expected);
    }

    #[test]
    fn only_coming_games_that_are_not_cancelled_clash() {
        let other = |change: fn(&mut Listed)| {
            let mut game = game(2, "F11", 10, (10, 0), (11, 0), "South Hall");
            change(&mut game);
            vec![
                self::game(1, "P12", 10, (10, 0), (11, 0), "North Hall"),
                game,
            ]
        };
        let cases = [
            other(|game| game.status = Status::Cancelled),
            other(|game| game.kind = Kind::Practice),
            other(|game| game.kind = Kind::Event),
            other(|game| game.team.clear()),
        ];
        assert_eq!(
            cases.map(|events| found(&events, &teams())),
            [(); 4].map(|()| vec![])
        );
    }

    #[test]
    fn a_played_game_has_no_mark() {
        let events = [
            game(1, "P12", 10, (10, 0), (11, 0), "North Hall"),
            game(2, "F11", 10, (10, 0), (11, 0), "South Hall"),
        ];
        let after = Stockholm.with_ymd_and_hms(2098, 8, 10, 11, 0, 0).unwrap();
        assert!(marks(&events, &teams(), None, after.to_utc(), MARGIN).is_empty());
    }

    #[test]
    fn a_clash_names_the_other_game_and_the_shared_coaches() {
        let events = [
            game(1, "P12", 10, (10, 0), (11, 0), "North Hall"),
            game(2, "F11", 10, (10, 0), (11, 0), "South Hall"),
        ];
        let now = Stockholm.with_ymd_and_hms(2098, 8, 1, 0, 0, 0).unwrap();
        let marked = marks(&events, &teams(), None, now.to_utc(), MARGIN);
        let clashes: Vec<_> = marked[&1]
            .clashes
            .iter()
            .map(|clash| (clash.with, clash.coaches.clone()))
            .collect();
        assert_eq!(clashes, [(2, vec!["Kim".to_string()])]);
    }

    #[test]
    fn coaches_with_one_name_are_two_people_without_one_user() {
        let mut teams = teams();
        for coach in teams.values_mut().flat_map(|team| &mut team.coaches) {
            coach.user = None;
        }
        teams.get_mut("P9").unwrap().coaches[0].user = Some(9);
        let events = [
            game(1, "P12", 10, (10, 0), (11, 0), "North Hall"),
            game(2, "F11", 10, (10, 0), (11, 0), "South Hall"),
            game(3, "P9", 10, (10, 0), (11, 0), "West Hall"),
        ];
        assert_eq!(found(&events, &teams), []);
    }

    #[test]
    fn coaches_linked_to_one_user_are_one_person_whatever_their_names() {
        let mut teams = teams();
        let user = 7;
        teams.get_mut("P12").unwrap().coaches[0].user = Some(user);
        teams.get_mut("P9").unwrap().coaches[0].user = Some(user);
        let events = [
            game(1, "P12", 10, (10, 0), (11, 0), "North Hall"),
            game(2, "P9", 10, (10, 0), (11, 0), "South Hall"),
        ];
        assert_eq!(found(&events, &teams), [(1, Mark::Clash), (2, Mark::Clash)]);
    }
}
