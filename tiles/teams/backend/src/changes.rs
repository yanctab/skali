//! What a sync does to the stored teams. Pure.

use std::collections::HashMap;

use skali_module_api::serde::Serialize;

use crate::list::Listed;
use crate::repo::Stored;

/// What a sync changes, or would change.
#[derive(Debug, Default, Serialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Changes {
    pub added: usize,
    pub updated: usize,
    /// The teams behind those numbers, in the order of the list.
    pub teams: Vec<Change>,
    /// The teams whose page could not be read: nothing of theirs is changed.
    pub failed: Vec<Failed>,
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
        failed: Vec::new(),
    }
}
