//! The pairs of games whose Clash or Tight a coach has set aside.

use std::collections::{BTreeMap, HashMap};

use chrono::{DateTime, Utc};
use skali_module_api::axum::extract::Path;
use skali_module_api::axum::http::StatusCode;
use skali_module_api::axum::response::{IntoResponse, Response};
use skali_module_api::axum::Json;
use skali_module_api::serde_json::json;
use skali_module_api::sqlx::{PgPool, Row};
use skali_module_api::{sqlx, Ctx, UserId};
use tile_teams_api::Team;

use crate::clashes::{self, Mark, Marked};
use crate::{api, game_changes, links, requests};

/// Who set a pair aside, and when.
#[derive(Debug, Clone, Copy)]
pub struct SetBy {
    pub user: UserId,
    pub at: DateTime<Utc>,
}

/// Every pair that is set aside, which counts for nobody.
#[derive(Debug, Default)]
pub struct Aside(HashMap<(i64, i64), SetBy>);

impl Aside {
    pub async fn load(db: &PgPool) -> Result<Self, sqlx::Error> {
        let rows = sqlx::query("SELECT * FROM calendar.set_aside")
            .fetch_all(db)
            .await?;
        let pairs = rows.into_iter().map(|row| {
            let pair = (row.try_get("one_id")?, row.try_get("other_id")?);
            let set = SetBy {
                user: row.try_get("set_by")?,
                at: row.try_get("set_at")?,
            };
            Ok((pair, set))
        });
        Ok(Self(pairs.collect::<Result<_, sqlx::Error>>()?))
    }

    /// Whether the two games are set aside, in either order.
    pub fn has(&self, one: i64, other: i64) -> bool {
        self.get(one, other).is_some()
    }

    fn get(&self, one: i64, other: i64) -> Option<SetBy> {
        self.0.get(&(one.min(other), one.max(other))).copied()
    }

    /// The ids of the games that `game` is set aside with.
    pub fn with(&self, game: i64) -> impl Iterator<Item = i64> + '_ {
        self.0.keys().filter_map(move |&(one, other)| {
            (one == game)
                .then_some(other)
                .or((other == game).then_some(one))
        })
    }

    /// Takes the set-aside clashes out of `marked`, so that a game's mark is
    /// the worst of those that count, and answers each pair that was taken
    /// with its mark and who set it aside.
    pub fn take_from(&self, marked: &mut BTreeMap<i64, Marked>) -> Vec<(i64, i64, Mark, SetBy)> {
        let mut taken = Vec::new();
        marked.retain(|&game, marked| {
            marked.clashes.retain(|clash| {
                let Some(set) = self.get(game, clash.with) else {
                    return true;
                };
                // Both games tell of the pair: it is answered once
                if game < clash.with {
                    taken.push((game, clash.with, clash.mark, set));
                }
                false
            });
            let worst = marked.clashes.iter().map(|clash| clash.mark).max();
            worst.inspect(|&worst| marked.mark = worst).is_some()
        });
        taken
    }
}

/// Whether the caller may undo what `by` set aside: who did it, or an admin of
/// the calendar.
pub async fn may_undo(ctx: &Ctx, by: UserId) -> bool {
    match ctx.actor().user() {
        Some(user) => user.id == by || ctx.authorize("configure", None).await.is_ok(),
        None => false,
    }
}

/// Why a pair was not set aside, or its set-aside not undone.
enum Error {
    Forbidden,
    NotClashing,
    NotSetAside,
    Database,
}

impl From<sqlx::Error> for Error {
    fn from(_: sqlx::Error) -> Self {
        Self::Database
    }
}

impl IntoResponse for Error {
    fn into_response(self) -> Response {
        let refused = |status: StatusCode, reason: &str| {
            (status, Json(json!({ "reason": reason }))).into_response()
        };
        match self {
            Self::Forbidden => refused(StatusCode::FORBIDDEN, "forbidden"),
            Self::NotClashing => refused(StatusCode::CONFLICT, "not_clashing"),
            Self::NotSetAside => refused(StatusCode::CONFLICT, "not_set_aside"),
            Self::Database => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
        }
    }
}

/// Whether the user is a coach of one of these calendar teams. Own links do
/// not make one.
pub fn coaches_one(user: UserId, teams: &HashMap<String, Team>, of: [&str; 2]) -> bool {
    let coached = requests::coached(user, teams);
    of.iter()
        .any(|team| coached.iter().any(|name| name == team))
}

/// Whether a clash with this mark can be set aside.
pub fn settable(mark: Mark) -> bool {
    matches!(mark, Mark::Clash | Mark::Tight)
}

async fn set(ctx: &Ctx, one: i64, other: i64) -> Result<(), Error> {
    let user = ctx.actor().user().ok_or(Error::Forbidden)?.id;
    let seen = links::seen(ctx, &[], true)
        .await
        .map_err(|_| Error::Database)?;
    let events = api::coming(ctx).await?;
    let team = |id| {
        let game = events.iter().find(|game| game.id == id);
        game.map(|game| game.team.as_str())
            .ok_or(Error::NotClashing)
    };
    if !coaches_one(user, &seen.paired, [team(one)?, team(other)?]) {
        return Err(Error::Forbidden);
    }
    let margin = game_changes::settings(ctx.db()).await?.margin;
    let marked = clashes::marks(&events, &seen.teams, None, chrono::Utc::now(), margin);
    let clashes = marked.get(&one).map(|marked| &marked.clashes);
    let clash = clashes.and_then(|clashes| clashes.iter().find(|clash| clash.with == other));
    if !clash.is_some_and(|clash| settable(clash.mark)) {
        return Err(Error::NotClashing);
    }
    sqlx::query(
        "INSERT INTO calendar.set_aside (one_id, other_id, set_by) VALUES ($1, $2, $3)
         ON CONFLICT DO NOTHING",
    )
    .bind(one.min(other))
    .bind(one.max(other))
    .bind(user)
    .execute(ctx.db())
    .await?;
    audit(ctx, "calendar.clash.set_aside", one, other).await;
    Ok(())
}

async fn undo(ctx: &Ctx, one: i64, other: i64) -> Result<(), Error> {
    ctx.actor().user().ok_or(Error::Forbidden)?;
    let aside = Aside::load(ctx.db()).await?;
    let set = aside.get(one, other).ok_or(Error::NotSetAside)?;
    if !may_undo(ctx, set.user).await {
        return Err(Error::Forbidden);
    }
    sqlx::query("DELETE FROM calendar.set_aside WHERE one_id = $1 AND other_id = $2")
        .bind(one.min(other))
        .bind(one.max(other))
        .execute(ctx.db())
        .await?;
    audit(ctx, "calendar.clash.set_aside_undone", one, other).await;
    Ok(())
}

async fn audit(ctx: &Ctx, action: &str, one: i64, other: i64) {
    let details = json!({ "games": [one.min(other), one.max(other)] });
    if let Err(error) = ctx.audit(action, None, details).await {
        tracing::error!(?error, "a set-aside is not in the audit log");
    }
}

fn answered(done: Result<(), Error>) -> Response {
    match done {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(error) => error.into_response(),
    }
}

/// `PUT /games/set-aside/{one}/{other}`, the ids of the two games.
pub async fn put(ctx: Ctx, Path((one, other)): Path<(i64, i64)>) -> Response {
    answered(set(&ctx, one, other).await)
}

/// `DELETE /games/set-aside/{one}/{other}`.
pub async fn delete(ctx: Ctx, Path((one, other)): Path<(i64, i64)>) -> Response {
    answered(undo(&ctx, one, other).await)
}
