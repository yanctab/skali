//! Which team of the `teams` module each team of the calendar is. The calendar
//! reads them through `teams.roster` only (ADR 0036).

use std::collections::HashMap;

use skali_module_api::axum::extract::rejection::JsonRejection;
use skali_module_api::axum::http::StatusCode;
use skali_module_api::axum::response::{IntoResponse, Response};
use skali_module_api::axum::Json;
use skali_module_api::serde::{Deserialize, Serialize};
use skali_module_api::serde_json::json;
use skali_module_api::{sqlx, Ctx, UserId};
use tile_teams_api::{Roster, Team};

use crate::repo::PairChoice;
use crate::{events, repo};

/// Whether `teams` has a team. Until it has, the calendar is not synced.
pub async fn teams_set_up(ctx: &Ctx) -> Result<bool, sqlx::Error> {
    Ok(!ctx.ask(Roster).await?.is_empty())
}

/// What two names of a team are compared by: the letters and digits, without
/// their case.
fn normalised(name: &str) -> String {
    name.chars()
        .filter(|char| char.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

/// The one team that `name` names; none when no team or more than one does.
fn named<'a>(roster: &'a [Team], name: &str) -> Option<&'a Team> {
    let name = normalised(name);
    let mut named = roster
        .iter()
        .filter(|team| !name.is_empty() && normalised(&team.name) == name);
    named.next().filter(|_| named.next().is_none())
}

/// The team of `teams` that `name` of the calendar is. A pair chosen by hand
/// holds over the name; while its team is gone, it is unpaired (ADR 0036 §5).
fn paired<'a>(
    roster: &'a [Team],
    by_hand: &HashMap<String, Option<i64>>,
    name: &str,
) -> Option<&'a Team> {
    match by_hand.get(name) {
        None => named(roster, name),
        // "No team"; and a chosen team that is gone is not paired by its name
        // again
        Some(chosen) => chosen.and_then(|id| roster.iter().find(|team| team.id == id)),
    }
}

/// [`Roster`], with each coach who has no name of their own named as their
/// user is now.
async fn roster(ctx: &Ctx) -> Result<Vec<Team>, sqlx::Error> {
    let mut roster = ctx.ask(Roster).await?;
    let unnamed = |team: &Team| {
        let coaches = team.coaches.iter().filter(|coach| coach.name.is_empty());
        coaches.filter_map(|coach| coach.user).collect::<Vec<_>>()
    };
    let ids: Vec<UserId> = roster.iter().flat_map(unnamed).collect();
    let names = ctx.display_names(&ids).await?;
    for coach in roster.iter_mut().flat_map(|team| &mut team.coaches) {
        let name = coach.user.and_then(|user| names.get(&user));
        if let Some(name) = name.filter(|_| coach.name.is_empty()) {
            coach.name.clone_from(name);
        }
    }
    Ok(roster)
}

/// The team of `teams` of each paired team of the calendar, by the calendar's
/// name of it.
pub async fn paired_teams(ctx: &Ctx) -> Result<HashMap<String, Team>, sqlx::Error> {
    let roster = roster(ctx).await?;
    let by_hand = repo::team_pairs(ctx.db()).await?.into_iter().collect();
    let names = events::teams(ctx.db(), None).await?;
    Ok(names
        .into_iter()
        .filter_map(|name| {
            let team = paired(&roster, &by_hand, &name)?.clone();
            Some((name, team))
        })
        .collect())
}

/// A team of the calendar, with what it is paired with.
#[derive(Debug, Serialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct CalendarTeam {
    pub name: String,
    /// The team of `teams` it is; none when it is unpaired.
    pub team_id: Option<i64>,
    /// An admin chose the pair.
    pub by_hand: bool,
    /// The team its name alone pairs it with.
    pub name_match: Option<i64>,
    /// The coaches of its team, none when it is unpaired.
    pub coaches: Vec<String>,
    /// Its colour, 1 to 16.
    pub colour: Option<i16>,
}

/// Every team that has an event in the calendar, by name.
pub async fn calendar_teams(ctx: &Ctx, roster: &[Team]) -> Result<Vec<CalendarTeam>, sqlx::Error> {
    let by_hand: HashMap<String, Option<i64>> =
        repo::team_pairs(ctx.db()).await?.into_iter().collect();
    let names = events::teams(ctx.db(), None).await?;
    let colours: HashMap<String, i16> = repo::team_colours(ctx.db()).await?.into_iter().collect();
    Ok(names
        .into_iter()
        .map(|name| {
            let team = paired(roster, &by_hand, &name);
            CalendarTeam {
                team_id: team.map(|team| team.id),
                by_hand: by_hand.contains_key(&name),
                name_match: named(roster, &name).map(|team| team.id),
                coaches: team
                    .into_iter()
                    .flat_map(|team| &team.coaches)
                    .map(|coach| coach.name.clone())
                    .collect(),
                colour: colours.get(&name).copied(),
                name,
            }
        })
        .collect())
}

/// `GET /admin/teams`: the calendar's teams, and the teams to pair them with.
pub async fn list(ctx: Ctx) -> Response {
    let listed = async {
        let roster = roster(&ctx).await?;
        let teams = calendar_teams(&ctx, &roster).await?;
        Ok::<_, sqlx::Error>((teams, roster))
    };
    let Ok((teams, roster)) = listed.await else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    // Field by field: the roster has the coaches' user ids
    let roster: Vec<_> = roster
        .into_iter()
        .map(|team| json!({ "id": team.id, "name": team.name, "group": team.group }))
        .collect();
    Json(json!({ "teams": teams, "roster": roster })).into_response()
}

/// The pair an admin chooses.
#[derive(Debug, Deserialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Chosen {
    /// A team of the calendar.
    team: String,
    /// The team of `teams` it is; null to pair it by its name again.
    team_id: Option<i64>,
    /// "No team": unpaired, whatever its name. Not with a `team_id`.
    #[serde(default)]
    unpaired: bool,
}

/// `PUT /admin/teams/pair`. The calendar's team is in the body, not the path:
/// a name can hold any character.
pub async fn pair(ctx: Ctx, chosen: Result<Json<Chosen>, JsonRejection>) -> Response {
    let refused =
        |status, reason: &str| (status, Json(json!({ "reason": reason }))).into_response();
    let failed = StatusCode::INTERNAL_SERVER_ERROR.into_response();
    let Ok(Json(chosen)) = chosen else {
        return refused(StatusCode::BAD_REQUEST, "pair_invalid");
    };
    let (Ok(roster), Ok(names)) = (ctx.ask(Roster).await, events::teams(ctx.db(), None).await)
    else {
        return failed;
    };
    let choice = match (chosen.team_id, chosen.unpaired) {
        (Some(_), true) => return refused(StatusCode::BAD_REQUEST, "pair_invalid"),
        (Some(id), false) => PairChoice::Team(id),
        (None, true) => PairChoice::NoTeam,
        (None, false) => PairChoice::ByName,
    };
    if !names.contains(&chosen.team) {
        return refused(StatusCode::NOT_FOUND, "calendar_team_unknown");
    }
    if let Some(id) = chosen.team_id {
        if !roster.iter().any(|team| team.id == id) {
            return refused(StatusCode::BAD_REQUEST, "team_unknown");
        }
    }
    if repo::save_team_pair(ctx.db(), &chosen.team, choice)
        .await
        .is_err()
    {
        return failed;
    }
    let target = chosen.team_id.map(|id| id.to_string());
    let audited = ctx
        .audit(
            "calendar.team.paired",
            target.as_deref().map(|id| ("team", id)),
            json!({ "calendar_team": chosen.team, "unpaired": chosen.unpaired }),
        )
        .await;
    match audited {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(_) => failed,
    }
}

/// The colour an admin gives a calendar team.
#[derive(Debug, Deserialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Recoloured {
    team: String,
    /// One of the sixteen team colours, 1 to 16.
    colour: i16,
}

/// `PUT /admin/teams/colour`.
pub async fn colour(ctx: Ctx, chosen: Result<Json<Recoloured>, JsonRejection>) -> Response {
    let refused =
        |status, reason: &str| (status, Json(json!({ "reason": reason }))).into_response();
    let failed = StatusCode::INTERNAL_SERVER_ERROR.into_response();
    let Ok(Json(Recoloured { team, colour })) = chosen else {
        return refused(StatusCode::BAD_REQUEST, "colour_invalid");
    };
    if !(1..=16).contains(&colour) {
        return refused(StatusCode::BAD_REQUEST, "colour_invalid");
    }
    let Ok(names) = events::teams(ctx.db(), None).await else {
        return failed;
    };
    if !names.contains(&team) {
        return refused(StatusCode::NOT_FOUND, "calendar_team_unknown");
    }
    if repo::save_team_colour(ctx.db(), &team, colour)
        .await
        .is_err()
    {
        return failed;
    }
    let details = json!({ "calendar_team": team, "colour": colour });
    match ctx.audit("calendar.team.coloured", None, details).await {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(_) => failed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_compared_without_case_spaces_and_punctuation() {
        assert_eq!(normalised("P-12 Vit."), normalised("p12vit"));
        assert_eq!(normalised("Flickor ÅTTA"), "flickoråtta");
    }
}
