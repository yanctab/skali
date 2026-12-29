//! `teams.roster`, what `teams` offers other modules (ADR 0036 §5). The types
//! are in the offer crate, `tiles/teams/api`.

use skali_module_api::sqlx::{self, PgPool};
use tile_teams_api::{Coach, Team};

use crate::repo;

/// The active teams, in the order of `GET /teams`.
pub async fn read(db: PgPool) -> Result<Vec<Team>, sqlx::Error> {
    let teams = repo::all(&db).await?.into_iter();
    Ok(teams
        .filter(|team| team.status == "active")
        .map(|team| Team {
            id: team.id,
            name: team.name,
            group: team.group,
            coaches: team
                .coaches
                .into_iter()
                .map(|coach| Coach {
                    name: coach.entry.coach.name,
                    user: coach.entry.user_id,
                })
                .collect(),
        })
        .collect())
}
