//! Group mode of the game schedule: with two or more coaches picked, which of
//! them can take each game of their shared teams, and whom a search suggests.

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use chrono::{DateTime, NaiveDate, TimeDelta, Utc};
use skali_module_api::serde::Serialize;
use tile_teams_api::Team;

use crate::aside::Aside;
use crate::clashes::{self, Game};
use crate::events::Listed;

/// A picked coach.
pub struct Coach {
    pub name: String,
    /// The calendar's names of their teams, own links among them.
    pub teams: BTreeSet<String>,
    /// Those of the teams that they have only as an own link.
    pub own: BTreeSet<String>,
}

/// A coach who cannot take a game.
#[derive(Debug, Serialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Busy {
    pub coach: String,
    /// Their game that is in the way.
    pub game: Listed,
    /// Whether it is another hall the same day, and not the time.
    pub hall: bool,
}

/// Why a free coach is not given a game beside those that they are given.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(crate = "skali_module_api::serde", rename_all = "snake_case")]
pub enum Why {
    /// The two are at the same time.
    Time,
    /// A crowded day allows one hall.
    HallLimit,
    /// Too little time between the two, whose halls differ or are not known.
    Tight,
    /// One team's games in two halls on a day.
    TeamHalls,
}

/// A free coach who is not given a game, for one that they are given.
#[derive(Debug, Serialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Taken {
    pub coach: String,
    /// Their suggested game that is in the way.
    pub game: Listed,
    pub why: Why,
}

/// A game that needs one of the coaches.
#[derive(Debug, Serialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct GroupGame {
    /// The game, with its fields beside these.
    #[serde(flatten)]
    pub game: Listed,
    pub free: Vec<String>,
    pub busy: Vec<Busy>,
    pub suggested: Option<String>,
    /// Told only of a game without a suggested coach.
    pub taken: Vec<Taken>,
    /// Never so for a team that a coach has only as an own link.
    pub no_coach: bool,
}

/// What the clash rules answer of a group.
#[derive(Debug, Serialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Group {
    /// The games that need a coach, the earliest first.
    pub games: Vec<GroupGame>,
}

/// The group's games among those that are `listed`.
pub fn among(mut games: Vec<GroupGame>, listed: &[Listed]) -> Group {
    let listed: HashSet<i64> = listed.iter().map(|game| game.id).collect();
    games.retain(|game| listed.contains(&game.game.id));
    Group { games }
}

/// The coming matches and cups with a venue that need one of `coaches`, who are in the order they
/// were picked. `picked` are the teams picked besides them.
pub fn group(
    events: &[Listed],
    paired: &HashMap<String, Team>,
    coaches: &[Coach],
    picked: &[String],
    now: DateTime<Utc>,
    margin: TimeDelta,
    aside: &Aside,
) -> Vec<GroupGame> {
    let limits = Limits::nodes(BUDGET);
    group_within(
        limits,
        events,
        paired,
        coaches,
        picked,
        now,
        (margin, aside),
    )
    .0
}

/// What a computation may use.
#[derive(Clone, Copy)]
struct Limits {
    /// The most search nodes, over all clusters.
    budget: usize,
    /// Search as without [`Reach`], to compare the answers.
    #[cfg(test)]
    unbounded: bool,
}

impl Limits {
    fn nodes(budget: usize) -> Self {
        Self {
            budget,
            #[cfg(test)]
            unbounded: false,
        }
    }

    /// Whether the search uses [`Reach`].
    #[cfg(not(test))]
    fn bounded(self) -> bool {
        true
    }

    #[cfg(test)]
    fn bounded(self) -> bool {
        !self.unbounded
    }
}

/// [`group`] within `limits`, and the search nodes that were searched.
fn group_within(
    limits: Limits,
    events: &[Listed],
    paired: &HashMap<String, Team>,
    coaches: &[Coach],
    picked: &[String],
    now: DateTime<Utc>,
    (margin, aside): (TimeDelta, &Aside),
) -> (Vec<GroupGame>, usize) {
    let by_id: HashMap<i64, &Listed> = events.iter().map(|event| (event.id, event)).collect();
    let mut games = clashes::coming(events, paired, None, now, margin);
    // Not final: nobody can tell what a game without a venue clashes with
    games.retain(|game| !game.hall.is_empty());
    for game in &mut games {
        game.aside = aside.with(game.id).collect();
    }
    let shared_teams = shared_teams(coaches, picked);
    let team = |game: &Game| by_id[&game.id].team.as_str();
    let (shared, others): (Vec<&Game>, Vec<&Game>) = games
        .iter()
        .partition(|game| shared_teams.contains(&team(game).to_lowercase()));
    // What each coach is held by anyway: the games of their other teams
    let fixed: Vec<Vec<&Game>> = coaches
        .iter()
        .map(|coach| {
            let theirs = |game: &&Game| coach.teams.contains(team(game));
            others.iter().copied().filter(theirs).collect()
        })
        .collect();
    let crowded = crowded_days(&games, &shared, &fixed);
    let halls_allowed: Vec<usize> = shared
        .iter()
        .map(|game| {
            if days(game).any(|day| crowded.contains(&day)) {
                1
            } else {
                2
            }
        })
        .collect();
    // For each game, what holds each coach, and whether it is the hall rule
    let held: Vec<Vec<Option<(&Game, bool)>>> = shared
        .iter()
        .zip(&halls_allowed)
        .map(|(game, &allowed)| {
            fixed
                .iter()
                .map(|fixed| held_by(game, fixed, allowed))
                .collect()
        })
        .collect();
    let search = Search {
        games: &shared,
        fixed: &fixed,
        held: &held,
        halls_allowed: &halls_allowed,
        limits,
        nodes: Cell::new(0),
    };
    let mut suggested = vec![None; shared.len()];
    for cluster in clusters(&shared) {
        for (&game, coach) in cluster.iter().zip(search.cluster(&cluster)) {
            suggested[game] = coach;
        }
    }
    let mut given: Vec<Vec<usize>> = vec![Vec::new(); coaches.len()];
    for (game, coach) in suggested.iter().enumerate() {
        if let &Some(coach) = coach {
            given[coach].push(game);
        }
    }
    let games = shared
        .iter()
        .enumerate()
        .map(|(index, game)| {
            let mut free = Vec::new();
            let mut busy = Vec::new();
            let mut taken = Vec::new();
            for (number, (coach, held)) in coaches.iter().zip(&held[index]).enumerate() {
                match held {
                    None => {
                        free.push(coach.name.clone());
                        if suggested[index].is_some() {
                            continue;
                        }
                        if let Some((other, why)) = search.taken(number, index, &given[number]) {
                            taken.push(Taken {
                                coach: coach.name.clone(),
                                game: by_id[&shared[other].id].clone(),
                                why,
                            });
                        }
                    }
                    Some((other, hall)) => busy.push(Busy {
                        coach: coach.name.clone(),
                        game: by_id[&other.id].clone(),
                        hall: *hall,
                    }),
                }
            }
            let suggested = suggested[index].map(|coach: usize| coaches[coach].name.clone());
            GroupGame {
                game: by_id[&game.id].clone(),
                free,
                busy,
                taken,
                no_coach: suggested.is_none() && !own_link(coaches, team(game)),
                suggested,
            }
        })
        .collect();
    (games, search.nodes.get())
}

/// Whether a coach has the team only as an own link: what nobody can tell of,
/// and so is never counted as without a coach.
fn own_link(coaches: &[Coach], team: &str) -> bool {
    coaches.iter().any(|coach| coach.own.contains(team))
}

/// The teams whose games need one of the coaches, in lower case: the picked
/// ones, else those that more than one coach has, else all of theirs.
fn shared_teams(coaches: &[Coach], picked: &[String]) -> HashSet<String> {
    if !picked.is_empty() {
        return picked.iter().map(|team| team.to_lowercase()).collect();
    }
    let mut had: HashMap<&str, usize> = HashMap::new();
    for team in coaches.iter().flat_map(|coach| &coach.teams) {
        *had.entry(team).or_default() += 1;
    }
    let several = had.values().any(|&count| count > 1);
    had.into_iter()
        .filter(|&(_, count)| count > 1 || !several)
        .map(|(team, _)| team.to_lowercase())
        .collect()
}

/// The days a game is on.
fn days<'a>(game: &'a Game) -> impl Iterator<Item = NaiveDate> + 'a {
    game.first_day.iter_days().take_while(|&day| game.on(day))
}

/// How many halls the games are in; a game without a venue is in none.
fn halls<'a>(games: impl IntoIterator<Item = &'a Game<'a>>) -> usize {
    let halls = games.into_iter().map(|game| game.hall.as_str());
    halls
        .filter(|hall| !hall.is_empty())
        .collect::<HashSet<_>>()
        .len()
}

/// The days with more than two games, shared and fixed, in more than two halls.
fn crowded_days(games: &[Game], shared: &[&Game], fixed: &[Vec<&Game>]) -> HashSet<NaiveDate> {
    let asked: HashSet<i64> = shared
        .iter()
        .chain(fixed.iter().flatten())
        .map(|game| game.id)
        .collect();
    let mut by_day: HashMap<NaiveDate, Vec<&Game>> = HashMap::new();
    for game in games.iter().filter(|game| asked.contains(&game.id)) {
        for day in days(game) {
            by_day.entry(day).or_default().push(game);
        }
    }
    by_day
        .into_iter()
        .filter(|(_, of_day)| of_day.len() > 2 && halls(of_day.iter().copied()) > 2)
        .map(|(day, _)| day)
        .collect()
}

/// Whether nobody can be at both by their times. Two games of one team can only
/// be at the same time: between halls, theirs is the rule of the day.
fn conflicts(one: &Game, other: &Game) -> bool {
    !one.set_aside(other)
        && if one.side == other.side {
            clashes::overlap(one, other)
        } else {
            clashes::by_times(one, other).is_some()
        }
}

/// Whether the two share a day.
fn same_day(one: &Game, other: &Game) -> bool {
    one.first_day <= other.last_day && other.first_day <= one.last_day
}

/// Whether the two are in different halls, both known, and count as that.
fn other_hall(one: &Game, other: &Game) -> bool {
    !one.set_aside(other)
        && !one.hall.is_empty()
        && !other.hall.is_empty()
        && one.hall != other.hall
}

/// Whether a coach who is given `other` cannot be given `game` too.
fn apart(game: &Game, other: &Game) -> bool {
    conflicts(game, other)
        || (game.side == other.side && same_day(game, other) && other_hall(game, other))
}

/// Whether being at `game` too takes a coach who is at `theirs` to more halls
/// on one of its days than `allowed`.
fn too_many_halls(game: &Game, theirs: &[&Game], allowed: usize) -> bool {
    days(game).any(|day| {
        let counted = |other: &&Game| other.on(day) && !game.set_aside(other);
        let of_day = theirs.iter().copied().filter(counted);
        halls(of_day.chain([game])) > allowed
    })
}

/// The game of `fixed` that keeps a coach from `game`, and whether it is for
/// being in another hall rather than at the same time.
fn held_by<'a>(
    game: &Game,
    fixed: &[&'a Game<'a>],
    allowed: usize,
) -> Option<(&'a Game<'a>, bool)> {
    if let Some(&other) = fixed.iter().find(|other| conflicts(game, other)) {
        return Some((other, false));
    }
    if !too_many_halls(game, fixed, allowed) {
        return None;
    }
    let elsewhere = fixed.iter().find(|other| {
        same_day(game, other)
            && !game.set_aside(other)
            && !other.hall.is_empty()
            && other.hall != game.hall
    });
    elsewhere.map(|&other| (other, true))
}

/// The games that bear on each other: those that clash, and those on one day in
/// different halls. Indexes into `games`, each cluster's in their order.
fn clusters(games: &[&Game]) -> Vec<Vec<usize>> {
    fn root(of: &mut [usize], mut game: usize) -> usize {
        while of[game] != game {
            of[game] = of[of[game]];
            game = of[game];
        }
        game
    }
    let mut of: Vec<usize> = (0..games.len()).collect();
    for (index, one) in games.iter().enumerate() {
        for (later, other) in games.iter().enumerate().skip(index + 1) {
            if conflicts(one, other) || (same_day(one, other) && other_hall(one, other)) {
                let (one, other) = (root(&mut of, index), root(&mut of, later));
                of[other] = one;
            }
        }
    }
    let mut clusters: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for game in 0..games.len() {
        clusters.entry(root(&mut of, game)).or_default().push(game);
    }
    clusters.into_values().collect()
}

/// The most games of a cluster that are searched in full.
const SEARCHED: usize = 14;

/// The most search nodes of one computation, over all its clusters, far more
/// than the clusters of an ordinary season need. It is a safety net: where the
/// bound of [`Reach`] is not met, as when two coaches can only take the same
/// game, a search may still try every way.
const BUDGET: usize = 1_000_000;

/// What the search reads. Games and coaches are told by their indexes.
struct Search<'a> {
    games: &'a [&'a Game<'a>],
    fixed: &'a [Vec<&'a Game<'a>>],
    held: &'a [Vec<Option<(&'a Game<'a>, bool)>>],
    halls_allowed: &'a [usize],
    limits: Limits,
    /// The search nodes visited so far, never more than the budget.
    nodes: Cell<usize>,
}

impl Search<'_> {
    /// Whether a coach who already has `given` of the cluster can take `game`.
    fn may_take(&self, coach: usize, game: usize, given: &[usize]) -> bool {
        if self.held[game][coach].is_some() {
            return false;
        }
        let of = self.games[game];
        let mut theirs: Vec<&Game> = given.iter().map(|&index| self.games[index]).collect();
        let excluded = theirs.iter().any(|other| apart(of, other));
        theirs.extend(&self.fixed[coach]);
        !excluded && !too_many_halls(of, &theirs, self.halls_allowed[game])
    }

    /// The game of `given` that keeps a free coach from `game`, and why.
    fn taken(&self, coach: usize, game: usize, given: &[usize]) -> Option<(usize, Why)> {
        let of = self.games[game];
        let theirs = given.iter().map(|&index| self.games[index]);
        let theirs: Vec<&Game> = theirs.chain(self.fixed[coach].iter().copied()).collect();
        let at_once = |&index: &usize| {
            let other = self.games[index];
            !of.set_aside(other) && clashes::overlap(of, other)
        };
        if let Some(other) = given.iter().copied().find(at_once) {
            return Some((other, Why::Time));
        }
        if self.halls_allowed[game] == 1 && too_many_halls(of, &theirs, 1) {
            let elsewhere = |&index: &usize| {
                same_day(of, self.games[index]) && other_hall(of, self.games[index])
            };
            let other = given.iter().copied().find(elsewhere)?;
            return Some((other, Why::HallLimit));
        }
        let tight = |&index: &usize| conflicts(of, self.games[index]);
        if let Some(other) = given.iter().copied().find(tight) {
            return Some((other, Why::Tight));
        }
        let elsewhere = |&index: &usize| {
            let other = self.games[index];
            of.side == other.side && same_day(of, other) && other_hall(of, other)
        };
        let other = given.iter().copied().find(elsewhere)?;
        Some((other, Why::TeamHalls))
    }

    /// A coach, or none, for each game of the cluster: in a small cluster so
    /// that the most games have one, else as [`greedy`](Self::greedy) gives
    /// them out. So too where the budget runs out, unless the search has found
    /// more by then.
    fn cluster(&self, cluster: &[usize]) -> Vec<Option<usize>> {
        if cluster.len() > SEARCHED {
            return self.greedy(cluster);
        }
        let mut given = vec![Vec::new(); self.fixed.len()];
        let mut best = (0, vec![None; cluster.len()]);
        let mut tried = Vec::with_capacity(cluster.len());
        let reach = self.reach(cluster);
        self.deeper(cluster, &reach, &mut given, &mut tried, 0, &mut best);
        if self.spent() {
            let greedy = self.greedy(cluster);
            if greedy.iter().flatten().count() > best.0 {
                return greedy;
            }
        }
        best.1
    }

    /// What tells how many games of the cluster can still get a coach.
    fn reach(&self, cluster: &[usize]) -> Reach {
        let mut excludes = vec![0; cluster.len()];
        let mut groups: Vec<u32> = Vec::new();
        for (later, &game) in cluster.iter().enumerate() {
            for (earlier, &other) in cluster[..later].iter().enumerate() {
                if apart(self.games[game], self.games[other]) {
                    excludes[later] |= 1 << earlier;
                    excludes[earlier] |= 1 << later;
                }
            }
            match groups
                .iter_mut()
                .find(|group| **group & !excludes[later] == 0)
            {
                Some(group) => *group |= 1 << later,
                None => groups.push(1 << later),
            }
        }
        let can = (0..self.fixed.len())
            .map(|coach| {
                (0..cluster.len())
                    .filter(|&at| self.may_take(coach, cluster[at], &[]))
                    .fold(0, |can, at| can | 1 << at)
            })
            .collect();
        Reach {
            excludes,
            groups,
            can,
        }
    }

    /// Each game in order to the first coach who can take it.
    fn greedy(&self, cluster: &[usize]) -> Vec<Option<usize>> {
        let mut given = vec![Vec::new(); self.fixed.len()];
        cluster
            .iter()
            .map(|&game| {
                let coach =
                    (0..given.len()).find(|&coach| self.may_take(coach, game, &given[coach]));
                if let Some(coach) = coach {
                    given[coach].push(game);
                }
                coach
            })
            .collect()
    }

    /// Whether the budget is used up.
    fn spent(&self) -> bool {
        self.nodes.get() >= self.limits.budget
    }

    /// Whether an earlier coach stands as `coach` does: with nothing given, and
    /// with the same games of their own. Trying `coach` too can only find the
    /// same answers with the two changing places, and the first of them stays.
    /// Without this, many coaches and many games at once take for ever.
    fn tried_as_another(&self, coach: usize, given: &[Vec<usize>]) -> bool {
        let own = |of: usize| self.fixed[of].iter().map(|game| game.id);
        given[coach].is_empty()
            && (0..coach).any(|other| given[other].is_empty() && own(other).eq(own(coach)))
    }

    /// Tries each coach, then none, for the next game of the cluster, as long as
    /// the budget lasts. The first best that is found stays.
    fn deeper(
        &self,
        cluster: &[usize],
        reach: &Reach,
        given: &mut [Vec<usize>],
        tried: &mut Vec<Option<usize>>,
        count: usize,
        best: &mut (usize, Vec<Option<usize>>),
    ) {
        if self.spent() {
            return;
        }
        self.nodes.set(self.nodes.get() + 1);
        if count > best.0 {
            // The games after these have no coach, until a deeper try gives one
            best.0 = count;
            best.1.clone_from(tried);
            best.1.resize(cluster.len(), None);
        }
        // None of what follows can beat the best. The games left are the cheaper
        // thing to count, so they are counted first
        if count + cluster.len() - tried.len() <= best.0 {
            return;
        }
        if self.limits.bounded() && count + reach.most(tried) <= best.0 {
            return;
        }
        let game = cluster[tried.len()];
        for coach in 0..given.len() {
            if !self.tried_as_another(coach, given) && self.may_take(coach, game, &given[coach]) {
                given[coach].push(game);
                tried.push(Some(coach));
                self.deeper(cluster, reach, given, tried, count + 1, best);
                tried.pop();
                given[coach].pop();
            }
        }
        tried.push(None);
        self.deeper(cluster, reach, given, tried, count, best);
        tried.pop();
    }
}

/// What a search of one cluster knows of which of its games can still get a
/// coach. A set of games is bits, by their places in the cluster, which has no
/// more than [`SEARCHED`] of them.
struct Reach {
    /// For each game, those that a coach who is given it cannot be given too.
    excludes: Vec<u32>,
    /// The games parted into groups, in each of which a coach can be given at
    /// most one: such as those at the same moment.
    groups: Vec<u32>,
    /// For each coach, the games that they can take beside their own.
    can: Vec<u32>,
}

impl Reach {
    /// At most how many of the games after those that are `tried` can get a
    /// coach: in each group no more than it has left, nor than there are
    /// coaches who can still take one of them.
    fn most(&self, tried: &[Option<usize>]) -> usize {
        let mut open = self.can.clone();
        for (at, coach) in tried.iter().enumerate() {
            if let &Some(coach) = coach {
                open[coach] &= !self.excludes[at];
            }
        }
        let left = u32::MAX << tried.len();
        self.groups
            .iter()
            .map(|group| {
                let games = group & left;
                let coaches = open.iter().filter(|&&open| open & games != 0).count();
                coaches.min(games.count_ones() as usize)
            })
            .sum()
    }
}

#[cfg(test)]
mod tests {
    use chrono::TimeZone;
    use chrono_tz::Europe::Stockholm;

    use crate::source::{Kind, Status};

    use super::*;

    /// A match of `team` of an hour on a day of August 2098, gathering half an
    /// hour before it starts.
    fn game(id: i64, team: &str, day: u32, from: (u32, u32), hall: &str) -> Listed {
        let at = Stockholm
            .with_ymd_and_hms(2098, 8, day, from.0, from.1, 0)
            .unwrap();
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
            starts_at: at,
            ends_at: at + chrono::Duration::hours(1),
            all_day: false,
            gathers_at: at - chrono::Duration::minutes(30),
            venue: hall.into(),
        }
    }

    fn coach(name: &str, teams: &[&str]) -> Coach {
        Coach {
            name: name.into(),
            teams: teams.iter().map(|team| team.to_string()).collect(),
            own: BTreeSet::new(),
        }
    }

    fn grouped(events: &[Listed], coaches: &[Coach], picked: &[&str]) -> Vec<GroupGame> {
        within(BUDGET, events, coaches, picked).0
    }

    /// The group with a budget of search nodes, and the nodes searched.
    fn within(
        budget: usize,
        events: &[Listed],
        coaches: &[Coach],
        picked: &[&str],
    ) -> (Vec<GroupGame>, usize) {
        let picked: Vec<_> = picked.iter().map(|team| team.to_string()).collect();
        let now = Stockholm.with_ymd_and_hms(2098, 8, 1, 0, 0, 0).unwrap();
        group_within(
            Limits::nodes(budget),
            events,
            &HashMap::new(),
            coaches,
            &picked,
            now.to_utc(),
            (clashes::MARGIN, &Aside::default()),
        )
    }

    /// Each game that needs a coach, and the one suggested.
    fn suggested(games: &[GroupGame]) -> Vec<(i64, Option<&str>)> {
        games
            .iter()
            .map(|game| (game.game.id, game.suggested.as_deref()))
            .collect()
    }

    #[test]
    fn a_shared_teams_game_goes_to_a_coach_not_held_by_a_team_of_their_own() {
        let coaches = [coach("Kim", &["F11", "P12"]), coach("Bo", &["F11", "P9"])];
        let events = [
            game(1, "F11", 10, (10, 0), "North Hall"),
            game(2, "P12", 10, (10, 0), "South Hall"),
            game(3, "F11", 11, (10, 0), "North Hall"),
            game(4, "P12", 11, (10, 0), "South Hall"),
            game(5, "P9", 11, (10, 0), "West Hall"),
        ];
        let games = grouped(&events, &coaches, &[]);
        assert_eq!(suggested(&games), [(1, Some("Bo")), (3, None)]);
        assert_eq!(
            games.iter().map(|game| game.no_coach).collect::<Vec<_>>(),
            [false, true]
        );
        let held: Vec<_> = games[0]
            .busy
            .iter()
            .map(|busy| (busy.coach.as_str(), busy.game.id, busy.hall))
            .collect();
        assert_eq!(
            (games[0].free.clone(), held),
            (vec!["Bo".to_string()], vec![("Kim", 2, false)])
        );
    }

    #[test]
    fn all_their_teams_are_shared_where_none_is_and_a_picked_team_alone_where_one_is() {
        let coaches = [coach("Kim", &["P12"]), coach("Bo", &["P9"])];
        let events = [
            game(1, "P12", 10, (10, 0), "North Hall"),
            game(2, "P9", 10, (10, 0), "South Hall"),
        ];
        assert_eq!(
            suggested(&grouped(&events, &coaches, &[])),
            [(1, Some("Kim")), (2, Some("Bo"))]
        );
        assert_eq!(
            suggested(&grouped(&events, &coaches, &["p9"])),
            [(2, Some("Bo"))]
        );
    }

    #[test]
    fn a_crowded_day_allows_each_coach_one_hall() {
        let coaches = [coach("Kim", &["F11", "P12"]), coach("Bo", &["F11", "P9"])];
        let mut events = vec![
            game(1, "P12", 10, (9, 0), "South Hall"),
            game(2, "F11", 10, (18, 0), "North Hall"),
        ];
        // Two games in two halls: two halls are allowed
        assert_eq!(
            suggested(&grouped(&events, &coaches, &[])),
            [(2, Some("Kim"))]
        );
        // Three in three: one hall each
        events.push(game(3, "P9", 10, (13, 0), "West Hall"));
        let games = grouped(&events, &coaches, &[]);
        let held: Vec<_> = games[0]
            .busy
            .iter()
            .map(|busy| (busy.coach.as_str(), busy.game.id, busy.hall))
            .collect();
        assert_eq!(
            (games[0].no_coach, held),
            (true, vec![("Kim", 1, true), ("Bo", 3, true)])
        );
    }

    #[test]
    fn a_cluster_is_searched_for_the_most_games_with_a_coach() {
        let coaches = [
            coach("Kim", &["P1", "P2", "K"]),
            coach("Bo", &["P1", "P2", "B"]),
        ];
        let events = [
            game(1, "P1", 10, (10, 0), "North Hall"),
            game(2, "P2", 10, (10, 45), "North Hall"),
            // Holds Bo at the second game only
            game(3, "B", 10, (11, 30), "North Hall"),
        ];
        assert_eq!(
            suggested(&grouped(&events, &coaches, &[])),
            [(1, Some("Bo")), (2, Some("Kim"))]
        );
    }

    #[test]
    fn a_tie_goes_to_the_coach_picked_first_and_the_earlier_game() {
        let coaches = [
            coach("Bo", &["P1", "P2", "P3"]),
            coach("Kim", &["P1", "P2", "P3"]),
        ];
        let events = [
            game(1, "P1", 10, (10, 0), "North Hall"),
            game(2, "P2", 10, (10, 0), "North Hall"),
            game(3, "P3", 10, (10, 0), "North Hall"),
        ];
        assert_eq!(
            suggested(&grouped(&events, &coaches, &[])),
            [(1, Some("Bo")), (2, Some("Kim")), (3, None)]
        );
    }

    #[test]
    fn no_coach_takes_one_team_in_two_halls_on_a_day() {
        let coaches = [coach("Kim", &["P1"]), coach("Bo", &["P1"])];
        let events = [
            game(1, "P1", 10, (9, 0), "North Hall"),
            game(2, "P1", 10, (15, 0), "South Hall"),
        ];
        assert_eq!(
            suggested(&grouped(&events, &coaches, &[])),
            [(1, Some("Kim")), (2, Some("Bo"))]
        );
    }

    #[test]
    fn overlapping_games_of_one_team_in_one_hall_need_a_coach_each() {
        let coaches = [coach("Kim", &["P1"]), coach("Bo", &["P1"])];
        let matches = [
            game(1, "P1", 10, (10, 0), "North Hall"),
            game(2, "P1", 10, (10, 45), "North Hall"),
            game(3, "P1", 10, (10, 45), "North Hall"),
        ];
        let cups = matches.clone().map(|game| Listed {
            kind: Kind::Cup,
            ..game
        });
        for events in [matches, cups] {
            let games = grouped(&events, &coaches, &[]);
            assert_eq!(
                suggested(&games),
                [(1, Some("Kim")), (2, Some("Bo")), (3, None)]
            );
            let why: Vec<Why> = games[2].taken.iter().map(|taken| taken.why).collect();
            assert_eq!(why, [Why::Time, Why::Time]);
        }
    }

    #[test]
    fn games_of_one_team_that_do_not_overlap_may_go_to_one_coach() {
        let coaches = [coach("Kim", &["P1"]), coach("Bo", &["P1"])];
        let events = [
            // The second gathers as the first ends
            game(1, "P1", 10, (10, 0), "North Hall"),
            game(2, "P1", 10, (11, 30), "North Hall"),
            // Two days, two halls and less than the tight margin between them
            game(3, "P1", 11, (22, 45), "North Hall"),
            game(4, "P1", 12, (0, 30), "South Hall"),
        ];
        assert_eq!(
            suggested(&grouped(&events, &coaches, &[])),
            [1, 2, 3, 4].map(|id| (id, Some("Kim")))
        );
    }

    #[test]
    fn fourteen_games_at_once_with_many_coaches_are_answered() {
        let teams: Vec<String> = (0..14).map(|team| format!("P{team}")).collect();
        let teams: Vec<&str> = teams.iter().map(String::as_str).collect();
        let coaches: Vec<Coach> = (0..12)
            .map(|at| coach(&format!("Coach {at}"), &teams))
            .collect();
        let events: Vec<Listed> = (0..)
            .zip(&teams)
            .map(|(id, team)| game(id, team, 10, (10, 0), "North Hall"))
            .collect();
        let games = grouped(&events, &coaches, &[]);
        let without = games.iter().filter(|game| game.no_coach).count();
        assert_eq!(
            (without, games[11].suggested.as_deref()),
            (2, Some("Coach 11"))
        );
    }

    /// A cluster of two games at once, of which Bo can take only the first,
    /// and `later` games of the same day in another hall that nobody is free
    /// for.
    fn cluster(later: i64, budget: usize) -> Vec<Option<String>> {
        let teams = ["P1", "P2"];
        let coaches = [
            coach("Kim", &[&teams[..], &["K"]].concat()),
            coach("Bo", &[&teams[..], &["B"]].concat()),
        ];
        let mut events = vec![
            game(1, "P1", 10, (10, 0), "North Hall"),
            game(2, "P2", 10, (10, 45), "North Hall"),
            game(3, "B", 10, (11, 30), "North Hall"),
            game(4, "B", 10, (15, 0), "South Hall"),
            game(5, "K", 10, (15, 0), "South Hall"),
        ];
        events.extend((0..later).map(|more| game(10 + more, "P1", 10, (15, 0), "South Hall")));
        let (games, _) = within(budget, &events, &coaches, &["P1", "P2"]);
        games[..2]
            .iter()
            .map(|game| game.suggested.clone())
            .collect()
    }

    #[test]
    fn up_to_fourteen_games_are_searched_in_full_and_more_are_given_out_in_order() {
        let named = |names: [Option<&str>; 2]| names.map(|name| name.map(str::to_string)).to_vec();
        assert_eq!(cluster(12, BUDGET), named([Some("Bo"), Some("Kim")]));
        assert_eq!(cluster(13, BUDGET), named([Some("Kim"), None]));
    }

    #[test]
    fn a_team_a_coach_has_only_as_an_own_link_is_never_without_a_coach() {
        let mut coaches = [coach("Kim", &["F11", "P12"]), coach("Bo", &["P9"])];
        // One game more than there are coaches: P12's is left over
        let events = [
            game(1, "F11", 10, (10, 0), "North Hall"),
            game(2, "P9", 10, (10, 0), "North Hall"),
            game(3, "P12", 10, (10, 0), "North Hall"),
        ];
        let left = |coaches: &[Coach]| {
            let games = grouped(&events, coaches, &[]);
            (games[2].suggested.clone(), games[2].no_coach)
        };
        assert_eq!(left(&coaches), (None, true));
        coaches[0].own.insert("P12".into());
        assert_eq!(left(&coaches), (None, false));
    }

    /// Fourteen games at once, and coaches who all have the fourteen teams and
    /// each a team of their own with a game on another day, so that no two of
    /// them stand the same.
    fn all_at_once(distinct: u32) -> (Vec<Listed>, Vec<Coach>) {
        let teams: Vec<String> = (0..14).map(|team| format!("P{team}")).collect();
        let mut events: Vec<Listed> = (0..)
            .zip(&teams)
            .map(|(id, team)| game(id, team, 10, (10, 0), "North Hall"))
            .collect();
        let mut coaches = Vec::new();
        for at in 0..distinct {
            let own = format!("Own {at}");
            events.push(game(
                100 + i64::from(at),
                &own,
                12 + at,
                (10, 0),
                "North Hall",
            ));
            let mut theirs: Vec<&str> = teams.iter().map(String::as_str).collect();
            theirs.push(&own);
            coaches.push(coach(&format!("Coach {at}"), &theirs));
        }
        (events, coaches)
    }

    #[test]
    fn fourteen_games_at_once_with_distinct_coaches_are_searched_far_within_the_budget() {
        for distinct in [7, 10, 13] {
            let (events, coaches) = all_at_once(distinct);
            let (games, nodes) = within(BUDGET, &events, &coaches, &[]);
            let with = games.iter().filter(|game| game.suggested.is_some()).count();
            assert_eq!(with, distinct as usize);
            assert!(nodes < BUDGET / 100, "{distinct} coaches: {nodes} nodes");
        }
    }

    /// Who is suggested and what keeps the others from each game, as searched
    /// with and without the bound, both to the end.
    fn with_and_without_the_bound(
        events: &[Listed],
        coaches: &[Coach],
        picked: &[&str],
    ) -> [String; 2] {
        let picked: Vec<_> = picked.iter().map(|team| team.to_string()).collect();
        let now = Stockholm.with_ymd_and_hms(2098, 8, 1, 0, 0, 0).unwrap();
        [false, true].map(|unbounded| {
            let limits = Limits {
                budget: usize::MAX,
                unbounded,
            };
            let (games, _) = group_within(
                limits,
                events,
                &HashMap::new(),
                coaches,
                &picked,
                now.to_utc(),
                (clashes::MARGIN, &Aside::default()),
            );
            format!("{games:?}")
        })
    }

    /// A game of `team` on a day of August 2098: start, end and hall.
    fn timed(id: i64, team: &str, day: u32, times: [(u32, u32); 2], hall: &str) -> Listed {
        let mut game = game(id, team, day, times[0], hall);
        game.ends_at = Stockholm
            .with_ymd_and_hms(2098, 8, day, times[1].0, times[1].1, 0)
            .unwrap();
        game
    }

    #[test]
    fn the_bound_does_not_change_the_answers_on_the_clusters_of_the_route_tests() {
        // The calendar of `tests/group.rs`, and Bo's own link there
        let mut coaches = [coach("Kim", &["P12", "F11"]), coach("Bo", &["F11", "P9"])];
        let events = [
            game(1, "F11", 10, (10, 0), "North Hall"),
            game(2, "P12", 10, (10, 0), "South Hall"),
            game(3, "F11", 11, (10, 0), "North Hall"),
            game(4, "P12", 11, (10, 0), "South Hall"),
            game(5, "P9", 11, (10, 0), "West Hall"),
        ];
        let [new, old] = with_and_without_the_bound(&events, &coaches, &[]);
        assert_eq!(new, old);
        coaches[1].teams.insert("P12".into());
        coaches[1].own.insert("P12".into());
        let [new, old] = with_and_without_the_bound(&events, &coaches, &[]);
        assert_eq!(new, old);

        // Its days of the 10th
        let coaches = [
            coach("Kim", &["P14", "P14 Blue"]),
            coach("Bo", &["P14", "P14 Blue", "F12", "Seniors"]),
        ];
        let crowded = |p14: u32| {
            vec![
                ("F12", [(9, 30), (11, 30)], "North Hall"),
                ("P14 Blue", [(10, 0), (11, 0)], "West Hall"),
                ("Seniors", [(10, 30), (12, 30)], "South Hall"),
                ("P14", [(p14, 0), (p14 + 1, 0)], "North Hall"),
            ]
        };
        let days = [
            crowded(13),
            crowded(10),
            vec![
                ("F12", [(10, 0), (14, 0)], "North Hall"),
                ("P14 Blue", [(10, 0), (11, 0)], "North Hall"),
                ("P14", [(11, 15), (12, 15)], "West Hall"),
            ],
            vec![
                ("F12", [(9, 0), (17, 0)], "North Hall"),
                ("P14", [(10, 0), (11, 0)], "North Hall"),
                ("P14", [(15, 0), (16, 0)], "West Hall"),
            ],
            vec![
                ("P14", [(10, 0), (11, 0)], ""),
                ("F12", [(12, 0), (13, 0)], ""),
                ("P14 Blue", [(12, 0), (13, 0)], "North Hall"),
            ],
        ];
        for day in days {
            let events: Vec<Listed> = (1..)
                .zip(day)
                .map(|(id, (team, times, hall))| timed(id, team, 10, times, hall))
                .collect();
            let [new, old] = with_and_without_the_bound(&events, &coaches, &[]);
            assert_eq!(new, old);
        }

        // Its two cups of one town
        let events: Vec<Listed> = (1..)
            .zip(["P14", "P14 Blue"])
            .map(|(id, team)| Listed {
                kind: Kind::Cup,
                ..game(id, team, 10, (10, 0), "North Hall, Lake Town")
            })
            .collect();
        let [new, old] = with_and_without_the_bound(&events, &coaches, &[]);
        assert_eq!(new, old);
    }

    #[test]
    fn the_bound_does_not_change_the_answers_on_generated_clusters() {
        // The same numbers on every run
        let mut seed = 179_u64;
        let mut below = move |limit: u32| {
            seed = seed
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (seed >> 33) as u32 % limit
        };
        let teams = ["P1", "P2", "P3", "P4", "P5", "P6"];
        let halls = ["North Hall", "South Hall", "West Hall"];
        let picked = ["P1", "P2", "P3", "P4"];
        for case in 0..500 {
            // Half of the cases in one hall, where more games bear on each other
            // and fewer coaches are held
            let halls = &halls[..if case % 2 == 0 { 1 } else { 3 }];
            let coaches: Vec<Coach> = (0..2 + below(4))
                .map(|at| {
                    let mut theirs: Vec<&str> = picked.to_vec();
                    // P5 and P6 are their own, which may hold them
                    theirs.extend(teams[4..].iter().filter(|_| below(3) == 0));
                    coach(&format!("Coach {at}"), &theirs)
                })
                .collect();
            let events: Vec<Listed> = (0..2 + i64::from(below(11)))
                .map(|id| {
                    let (hour, minute) = (10 + below(4), 15 * below(4));
                    let times = [(hour, minute), (hour + 1, minute)];
                    let hall = halls[below(halls.len() as u32) as usize];
                    let team = teams[below(6) as usize];
                    timed(id, team, 10 + below(2), times, hall)
                })
                .collect();
            let [new, old] = with_and_without_the_bound(&events, &coaches, &picked);
            assert_eq!(new, old, "case {case}");
        }
    }

    #[test]
    fn a_search_stops_at_its_budget_and_still_gives_every_coach_a_game() {
        let (events, coaches) = all_at_once(8);
        let (games, nodes) = within(5, &events, &coaches, &[]);
        let with = games.iter().filter(|game| game.suggested.is_some()).count();
        // Five nodes find four games with a coach; greedy gives each coach one
        assert_eq!((nodes, with), (5, 8));
    }

    #[test]
    fn a_normal_cluster_is_searched_in_full_within_the_budget() {
        let answer = cluster(0, BUDGET);
        assert_eq!(answer, [Some("Bo".to_string()), Some("Kim".to_string())]);
    }

    #[test]
    fn a_cluster_takes_the_greedy_answer_where_the_budget_found_less() {
        assert_eq!(cluster(0, 1), [Some("Kim".to_string()), None]);
    }

    #[test]
    fn the_clusters_after_the_budget_ran_out_are_given_out_in_order() {
        let coaches = [
            coach("Kim", &["P1", "P2", "K"]),
            coach("Bo", &["P1", "P2", "B"]),
        ];
        let mut events = Vec::new();
        // The same two games at once on two days, which Bo can take only the
        // first of
        for (first, day) in [(1, 10), (11, 12)] {
            events.extend([
                game(first, "P1", day, (10, 0), "North Hall"),
                game(first + 1, "P2", day, (10, 45), "North Hall"),
                game(first + 2, "B", day, (11, 30), "North Hall"),
            ]);
        }
        // Enough for the first cluster only
        let (all, nodes) = within(BUDGET, &events[..3], &coaches, &["P1", "P2"]);
        let (games, _) = within(nodes, &events, &coaches, &["P1", "P2"]);
        assert_eq!(
            (suggested(&all), suggested(&games)),
            (
                vec![(1, Some("Bo")), (2, Some("Kim"))],
                vec![
                    (1, Some("Bo")),
                    (2, Some("Kim")),
                    (11, Some("Kim")),
                    (12, None)
                ]
            )
        );
    }
}
