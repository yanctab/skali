//! What a sync does to the stored teams. Pure.

use std::collections::{HashMap, HashSet};

use skali_module_api::serde::Serialize;

use crate::coaches::{Coach, Reading};
use crate::list::Listed;
use crate::practices::Practice;
use crate::repo::Stored;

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
            Some(Change {
                change,
                name: team.name.clone(),
                group: team.group.clone(),
                path: team.path.clone(),
            })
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

    /// Adds what the page of a team says; `coached` and `practised` are the
    /// paths of the teams that had coaches and practices from their page.
    pub fn read(
        &mut self,
        team: &Listed,
        read: &Reading,
        coached: &HashSet<String>,
        practised: &HashSet<String>,
    ) {
        let named = Named::from(team);
        if read.practices.is_empty() && practised.contains(&team.path) {
            self.lost_practices.push(named.clone());
        }
        if read.coaches.is_empty() {
            if coached.contains(&team.path) {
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
