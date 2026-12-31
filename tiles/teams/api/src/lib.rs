//! What the `teams` module offers other modules (ADR 0036): the name of each
//! offer and the types of its answer, and nothing else.

use skali_module_api::{Offer, UserId};

/// `teams.roster`: the active teams with their coaches, in the order of
/// `GET /teams`.
pub struct Roster;

impl Offer for Roster {
    const NAME: &'static str = "teams.roster";
    type Answer = Vec<Team>;
}

/// An active team, a manual one included.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Team {
    /// Stays when the name changes.
    pub id: i64,
    pub name: String,
    /// The heading it stands under, empty when there is none.
    pub group: String,
    pub coaches: Vec<Coach>,
}

/// A coach of a team.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Coach {
    /// Empty for a coach who is made of their user alone, and so has no name of
    /// their own: the one who asks names them with `Ctx::display_names`, and
    /// never stores it (ADR 0016).
    pub name: String,
    /// The linked skali user, none until an admin links one. Never for the
    /// public.
    pub user: Option<UserId>,
}
