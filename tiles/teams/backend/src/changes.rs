//! What a sync does to the stored teams. Pure.

use std::collections::{HashMap, HashSet};

use skali_module_api::serde::Serialize;
use skali_module_api::UserId;

use crate::coaches::{Coach, Reading};
use crate::links::{name_key, Names, Why};
use crate::list::Listed;
use crate::practices::Practice;
use crate::repo::{AdminEntry, AdminTeam, LinkedCoach, Stored};

/// What a sync changes, or would change.
#[derive(Debug, Default, Serialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Changes {
    pub added: usize,
    pub updated: usize,
    /// The teams behind those numbers, in the order of the list.
    pub teams: Vec<Change>,
    /// The teams that left the list: no member sees them until an admin
    /// decides, or they come back.
    pub delisted: Vec<Named>,
    /// The delisted teams that are on the list again.
    pub returned: Vec<Named>,
    /// The teams whose page could not be read: nothing of theirs is changed.
    pub failed: Vec<Failed>,
    /// What each team's page that was read says.
    pub pages: Vec<Page>,
    /// The teams whose page has no coaches.
    pub without_coaches: Vec<Named>,
    /// Those of them that had coaches from their page before.
    pub lost_coaches: Vec<Named>,
    /// The teams that had practices from their page before, and now none.
    pub lost_practices: Vec<Named>,
    /// The coaches of the active teams that are linked to no user, as they
    /// stand after the sync, or would after a dry run.
    pub without_user: Vec<CoachOf>,
    /// For a dry run: the coaches of the active teams as the sync would leave
    /// them, which [`without_user`] makes `without_user` of.
    #[serde(skip)]
    pub coaches_after: Vec<Linked>,
    /// The coaches the sync links to a user, or would.
    pub linked: Vec<CoachOf>,
    /// The coaches it could not link, for want of one user with the name.
    pub not_linked: Vec<NotLinked>,
}

/// A coach of an active team, and the user they are linked to. One that a dry
/// run would add has no `id` or `team_id`.
#[derive(Debug)]
pub struct Linked {
    pub id: i64,
    pub team_id: i64,
    pub team: String,
    pub coach: String,
    pub user: Option<UserId>,
    pub manual: bool,
    /// The link was taken away by hand.
    pub unlinked: bool,
}

/// A coach by their team's name and their own.
#[derive(Debug, Serialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct CoachOf {
    pub team: String,
    pub coach: String,
}

#[derive(Debug, Serialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct NotLinked {
    #[serde(skip)]
    pub team_id: i64,
    pub team: String,
    pub coach: String,
    pub why: Why,
}

#[derive(Debug, Serialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Page {
    pub name: String,
    pub path: String,
    pub coaches: Vec<Coach>,
    pub practices: Vec<Practice>,
    /// The lines that could not be read.
    pub unread: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Named {
    pub name: String,
    pub path: String,
}

#[derive(Debug, Serialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Failed {
    pub name: String,
    pub path: String,
    pub why: String,
}

#[derive(Debug, Serialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Change {
    pub change: Kind,
    pub name: String,
    pub group: String,
    pub path: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(crate = "skali_module_api::serde", rename_all = "lowercase")]
pub enum Kind {
    Added,
    Updated,
}

/// How the teams on the list differ from the stored ones. A new place in the
/// list is no update.
pub fn between(listed: &[Listed], stored: &HashMap<String, Stored>) -> Changes {
    let teams: Vec<Change> = listed
        .iter()
        .filter_map(|team| {
            let change = match stored.get(&team.path) {
                None => Kind::Added,
                Some(before) if before.name != team.name || before.group != team.group => {
                    Kind::Updated
                }
                Some(_) => return None,
            };
            Some(Change::of(change, team))
        })
        .collect();
    let count = |kind| teams.iter().filter(|team| team.change == kind).count();
    Changes {
        added: count(Kind::Added),
        updated: count(Kind::Updated),
        teams,
        delisted: delisted(listed, stored),
        returned: listed
            .iter()
            .filter(|team| stored.get(&team.path).is_some_and(|before| before.delisted))
            .map(Named::from)
            .collect(),
        failed: Vec::new(),
        pages: Vec::new(),
        without_coaches: Vec::new(),
        lost_coaches: Vec::new(),
        lost_practices: Vec::new(),
        without_user: Vec::new(),
        coaches_after: Vec::new(),
        linked: Vec::new(),
        not_linked: Vec::new(),
    }
}

/// The active teams that are no longer on the list, in the order they had.
fn delisted(listed: &[Listed], stored: &HashMap<String, Stored>) -> Vec<Named> {
    let on_list: HashSet<&str> = listed.iter().map(|team| team.path.as_str()).collect();
    let mut gone: Vec<(&String, &Stored)> = stored
        .iter()
        .filter(|(path, team)| !team.removed && !team.delisted && !on_list.contains(path.as_str()))
        .collect();
    gone.sort_by_key(|(path, team)| (team.position, *path));
    gone.into_iter()
        .map(|(path, team)| Named {
            name: team.name.clone(),
            path: path.clone(),
        })
        .collect()
}

impl Change {
    fn of(change: Kind, team: &Listed) -> Self {
        Change {
            change,
            name: team.name.clone(),
            group: team.group.clone(),
            path: team.path.clone(),
        }
    }
}

impl From<&Listed> for Named {
    fn from(team: &Listed) -> Self {
        Named {
            name: team.name.clone(),
            path: team.path.clone(),
        }
    }
}

impl Changes {
    /// The paths of the teams of each thing a run records, by its name.
    pub fn by_kind(&self) -> impl Iterator<Item = (&'static str, &str)> {
        let changed = self.teams.iter().map(|team| {
            let kind = match team.change {
                Kind::Added => "added",
                Kind::Updated => "updated",
            };
            (kind, team.path.as_str())
        });
        let found = [
            ("delisted", &self.delisted),
            ("returned", &self.returned),
            ("without_coaches", &self.without_coaches),
            ("lost_coaches", &self.lost_coaches),
            ("lost_practices", &self.lost_practices),
        ];
        changed.chain(
            found
                .into_iter()
                .flat_map(|(kind, teams)| teams.iter().map(move |team| (kind, team.path.as_str()))),
        )
    }

    /// Gives each of the coaches from a page that has no user, and was not
    /// unlinked by hand, the one user of `names` with their name, and notes
    /// who was given one and who was not.
    pub fn link(&mut self, coaches: &mut [Linked], names: &Names) {
        for one in coaches {
            if one.manual || one.unlinked || one.user.is_some() {
                continue;
            }
            match names.only(&one.coach) {
                Ok(user) => {
                    one.user = Some(user);
                    self.linked.push(CoachOf {
                        team: one.team.clone(),
                        coach: one.coach.clone(),
                    });
                }
                Err(why) => self.not_linked.push(NotLinked {
                    team_id: one.team_id,
                    team: one.team.clone(),
                    coach: one.coach.clone(),
                    why,
                }),
            }
        }
    }

    /// Counts as updated a team whose page now gives other coach names than
    /// are stored in `coached`; the order and the roles of the names are none.
    pub fn renamed(
        &mut self,
        listed: &[Listed],
        pages: &[Option<Reading>],
        coached: &HashMap<String, Vec<String>>,
    ) {
        let sorted = |mut names: Vec<String>| {
            names.sort();
            names
        };
        for (team, page) in listed.iter().zip(pages) {
            // A page that was not read says nothing
            let Some(read) = page else { continue };
            if self.teams.iter().any(|change| change.path == team.path) {
                continue;
            }
            let before = coached.get(&team.path).cloned().unwrap_or_default();
            let now = read.coaches.iter().map(|coach| coach.name.clone());
            if sorted(before) != sorted(now.collect()) {
                self.teams.push(Change::of(Kind::Updated, team));
                self.updated += 1;
            }
        }
        // In the order of the list, as the others are
        self.teams
            .sort_by_key(|change| listed.iter().position(|team| team.path == change.path));
    }

    /// Adds what the page of a team says; `coached` and `practised` have the
    /// paths of the teams that had coaches and practices from their page.
    pub fn read(
        &mut self,
        team: &Listed,
        read: &Reading,
        coached: &HashMap<String, Vec<String>>,
        practised: &HashSet<String>,
    ) {
        let named = Named::from(team);
        if read.practices.is_empty() && practised.contains(&team.path) {
            self.lost_practices.push(named.clone());
        }
        if read.coaches.is_empty() {
            if coached.contains_key(&team.path) {
                self.lost_coaches.push(named.clone());
            }
            self.without_coaches.push(named);
        }
        self.pages.push(Page {
            name: team.name.clone(),
            path: team.path.clone(),
            coaches: read.coaches.clone(),
            practices: read.practices.clone(),
            unread: read.unread.clone(),
        });
    }
}

/// The coaches of the active teams, in their order, with their users.
pub fn linked(teams: Vec<AdminTeam>) -> Vec<Linked> {
    let active = teams.into_iter().filter(|team| team.status == "active");
    active
        .flat_map(|team| {
            let (team_id, name) = (team.id, team.name);
            team.coaches.into_iter().map(move |coach| Linked {
                id: coach.id,
                team_id,
                team: name.clone(),
                coach: coach.entry.coach.name,
                user: coach.entry.user_id,
                manual: coach.manual,
                unlinked: coach.entry.unlinked,
            })
        })
        .collect()
}

/// Those of the coaches whose user is not one of `users`: an id that no
/// account has is no user (ADR 0037).
pub fn without_user(coaches: Vec<Linked>, users: impl Fn(UserId) -> bool) -> Vec<CoachOf> {
    coaches
        .into_iter()
        .filter(|coach| !coach.user.is_some_and(&users))
        .map(|coach| CoachOf {
            team: coach.team,
            coach: coach.coach,
        })
        .collect()
}

/// The coaches of the active teams as storing this sync would leave them,
/// in the order [`crate::repo::all`] would then give: `listed` with what was
/// read of each one's `pages`, against the teams that are stored now.
pub fn after(listed: &[Listed], pages: &[Option<Reading>], stored: Vec<AdminTeam>) -> Vec<Linked> {
    let (crawled, manual): (Vec<_>, Vec<_>) = stored.into_iter().partition(|team| !team.manual);
    let mut crawled: HashMap<String, AdminTeam> = crawled
        .into_iter()
        .filter_map(|team| Some((team.path.clone()?, team)))
        .collect();
    let mut teams = Vec::new();
    for ((position, team), page) in (0_i32..).zip(listed).zip(pages) {
        let before = crawled.remove(&team.path);
        // One removed meanwhile is left as it is
        if before.as_ref().is_some_and(|team| team.status == "removed") {
            continue;
        }
        let mut coaches = before.map(|team| team.coaches).unwrap_or_default();
        if let Some(read) = page {
            // As storing does: one whose name is still there keeps their link,
            // or that it was taken away
            let (gone, kept): (Vec<_>, Vec<_>) =
                coaches.into_iter().partition(|coach| !coach.manual);
            let links: HashMap<String, (Option<UserId>, bool)> = gone
                .into_iter()
                .map(|coach| {
                    let link = (coach.entry.user_id, coach.entry.unlinked);
                    (name_key(&coach.entry.coach.name), link)
                })
                .collect();
            let read = read.coaches.iter().map(|coach| {
                let (user_id, unlinked) = links
                    .get(&name_key(&coach.name))
                    .copied()
                    .unwrap_or_default();
                AdminEntry {
                    id: 0,
                    manual: false,
                    entry: LinkedCoach {
                        coach: coach.clone(),
                        from_user: false,
                        user_id,
                        unlinked,
                        user: None,
                    },
                }
            });
            coaches = read.chain(kept).collect();
        }
        teams.push(AdminTeam {
            id: i64::MAX,
            status: "active".to_string(),
            manual: false,
            group: team.group.clone(),
            name: team.name.clone(),
            coaches,
            practices: Vec::new(),
            path: Some(team.path.clone()),
            position,
        });
    }
    // The order of `all`: a manual team after the last listed team of its
    // group, those of a group not listed after them
    let mut last: HashMap<String, i32> = HashMap::new();
    for team in &teams {
        last.insert(team.group.clone(), team.position);
    }
    teams.extend(manual.into_iter().filter(|team| team.status == "active"));
    teams.sort_by_cached_key(|team| {
        let place = match team.manual {
            true => last.get(&team.group).copied(),
            false => Some(team.position),
        };
        (
            team.group.is_empty(),
            place.is_none(),
            place,
            team.manual,
            team.group.clone(),
            team.position,
            team.name.clone(),
            team.id,
        )
    });
    linked(teams)
}
