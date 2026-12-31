//! A person's own links, "I also play in this team": part of their saved filter
//! of the game schedule, and counted in their own view only. A linked team's
//! games are busy time for the coach, by the rules of [`crate::clashes`].

use std::collections::{HashMap, HashSet};

use skali_module_api::axum::extract::rejection::JsonRejection;
use skali_module_api::axum::extract::Query;
use skali_module_api::axum::response::{IntoResponse, Response};
use skali_module_api::axum::Json;
use skali_module_api::serde::{Deserialize, Serialize};
use skali_module_api::{Ctx, DisplayNames, UserId};
use tile_teams_api::{Coach, Team};

use crate::api::{self, Asked, ReadError};
use crate::clashes::Person;
use crate::{pairs, repo};

/// A coach, by the name the person wrote or picked, and a team of the calendar.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Link {
    pub coach: String,
    pub team: String,
}

/// The body of `POST /games` and `POST /games/clashes`: a visitor's links, sent
/// here so that the names they typed are in no address, and so in no access log.
#[derive(Debug, Deserialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Linked {
    links: Vec<Link>,
}

/// What a `POST` asks: the parameters of the `GET`, and the links of the body.
fn posted(
    parameters: Vec<(String, String)>,
    body: Result<Json<Linked>, JsonRejection>,
) -> Result<Asked, ReadError> {
    let Json(Linked { links }) = body.map_err(|_| ReadError::LinkInvalid)?;
    Ok(Asked {
        links,
        ..parameters.into()
    })
}

/// `POST /games`: [`api::read_games`] with links.
pub async fn read_games(
    ctx: Ctx,
    Query(parameters): Query<Vec<(String, String)>>,
    body: Result<Json<Linked>, JsonRejection>,
) -> Response {
    match posted(parameters, body) {
        Ok(asked) => api::answered("games", api::games(&ctx, asked).await),
        Err(error) => api::unread(error),
    }
}

/// `POST /games/clashes`: [`api::read_clashes`] with links.
pub async fn read_clashes(
    ctx: Ctx,
    Query(parameters): Query<Vec<(String, String)>>,
    body: Result<Json<Linked>, JsonRejection>,
) -> Response {
    let read = match posted(parameters, body) {
        Ok(asked) => api::clashes(&ctx, asked).await,
        Err(error) => Err(error),
    };
    match read {
        Ok(clashes) => Json(clashes).into_response(),
        Err(error) => api::unread(error),
    }
}

/// The teams and coaches as one person sees them.
pub struct Seen {
    /// The paired teams of the club, as `teams` has them.
    pub paired: HashMap<String, Team>,
    /// [`Seen::paired`] with the linked coaches, by the calendar's name of the
    /// team: what the clash rules read. A linked team can be an unpaired one.
    pub teams: HashMap<String, Team>,
    /// Who can be picked, with the linked teams; none to a visitor.
    pub people: Vec<Person>,
    /// The calendar teams a coach has by a link only.
    own: HashSet<(UserId, String)>,
}

impl Seen {
    /// Whether the coach has this team of the calendar by an own link only.
    /// A coach that is linked to no user has a made-up, negative id.
    pub fn only_own(&self, user: UserId, team: &str) -> bool {
        self.own.contains(&(user, team.to_string()))
    }
}

/// What the caller sees with their links. A visitor's links are those `asked`
/// for; a logged-in user's are those kept on the server, and `asked` is passed
/// over. Without `kept` those are not read: the user sees the club as it is.
pub async fn seen(ctx: &Ctx, asked: &[Link], kept: bool) -> Result<Seen, ReadError> {
    let failed = |_| ReadError::Database;
    let paired = pairs::paired_teams(ctx).await.map_err(failed)?;
    let (links, people) = match ctx.actor().user() {
        Some(user) => {
            let saved = match kept {
                true => repo::saved_filter(ctx.db(), user.id, "games")
                    .await
                    .map_err(failed)?,
                false => None,
            };
            let links = saved.map(|filter| filter.links).unwrap_or_default();
            let people = api::pickable(ctx, paired.clone()).await.map_err(failed)?;
            (links, people)
        }
        // No coach of the club: which teams one has would show in the marks,
        // and coach names are not for a visitor (ADR 0036 §5)
        None => (asked.to_vec(), Vec::new()),
    };
    let mut seen = with_links(links, paired, people);
    // A visitor is told no coach name, so none is looked up for one
    let users = match ctx.actor().user() {
        Some(_) => {
            let coaches = seen.paired.values().flat_map(|team| &team.coaches);
            let linked: Vec<UserId> = coaches.filter_map(|coach| coach.user).collect();
            ctx.display_names(&linked).await.map_err(failed)?
        }
        None => DisplayNames::new(),
    };
    one_name_each(&mut seen.paired, &users);
    one_name_each(&mut seen.teams, &users);
    Ok(seen)
}

/// Names each linked coach as their user is named, whatever their coach row is
/// called: the name the chips have. A user with two rows in a team is one coach
/// of it, and one clash's shared coach once.
fn one_name_each(teams: &mut HashMap<String, Team>, users: &DisplayNames) {
    for team in teams.values_mut() {
        let mut linked = HashSet::new();
        team.coaches
            .retain(|coach| coach.user.is_none_or(|user| linked.insert(user)));
        for coach in &mut team.coaches {
            if let Some(name) = coach.user.and_then(|user| users.get(&user)) {
                coach.name = name.to_string();
            }
        }
    }
}

/// Adds each link's coach to its team. A name is that of a person in `people`,
/// else of a new one, who is only what the links say. Case does not matter.
fn with_links(links: Vec<Link>, paired: HashMap<String, Team>, mut people: Vec<Person>) -> Seen {
    let mut teams = paired.clone();
    let mut own = HashSet::new();
    // Below zero, so that a made-up id is never a user's or a team's
    let mut made_up = 0;
    for link in links {
        let (name, team) = (link.coach.trim(), link.team);
        if name.is_empty() || team.is_empty() {
            continue;
        }
        let lower = name.to_lowercase();
        let found = people
            .iter()
            .position(|person| person.name.to_lowercase() == lower);
        let index = found.unwrap_or_else(|| {
            people.push(Person {
                name: name.to_string(),
                teams: Default::default(),
                users: Default::default(),
            });
            people.len() - 1
        });
        let person = &mut people[index];
        // A coach linked to no user, or a new name, is one person from here on
        let mut added: Vec<String> = Vec::new();
        if person.users.is_empty() {
            made_up -= 1;
            person.users.insert(made_up);
            added.extend(person.teams.iter().cloned());
        }
        added.push(team.clone());
        for calendar in added {
            let entry = teams.entry(calendar.clone()).or_insert_with(|| {
                made_up -= 1;
                Team {
                    id: made_up,
                    name: calendar.clone(),
                    group: String::new(),
                    coaches: Vec::new(),
                }
            });
            for &user in &person.users {
                // Twice in one team would count each of its games twice
                if entry.coaches.iter().all(|coach| coach.user != Some(user)) {
                    entry.coaches.push(Coach {
                        name: person.name.clone(),
                        user: Some(user),
                    });
                }
                if !person.teams.contains(&calendar) {
                    own.insert((user, calendar.clone()));
                }
            }
        }
        person.teams.insert(team);
    }
    people.sort_by(|one, other| one.name.cmp(&other.name));
    Seen {
        paired,
        teams,
        people,
        own,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_team_a_coach_has_by_a_link_only_is_told_from_their_own() {
        let coach = Coach {
            name: "Kim".into(),
            user: Some(5),
        };
        let team = Team {
            id: 1,
            name: "P12".into(),
            group: String::new(),
            coaches: vec![coach],
        };
        let paired: HashMap<_, _> = [("P12".to_string(), team)].into();
        let people = crate::clashes::people(&paired, &Default::default());
        let links = ["P12", "F11"].map(|team| Link {
            coach: "Kim".into(),
            team: team.into(),
        });
        let seen = with_links(links.into(), paired, people);
        assert_eq!(
            ["P12", "F11"].map(|team| seen.only_own(5, team)),
            [false, true]
        );
    }
}
