//! The audit log: who did what, when and from where. It never holds
//! passwords, session ids or link secrets.

use std::net::IpAddr;

use chrono::{DateTime, Utc};
use serde::Serialize;
use sqlx::{PgConnection, PgExecutor, PgPool, Row};

use super::store::UserId;

/// Who did the thing that is logged.
#[derive(Debug, Clone, Copy)]
pub enum Actor {
    User(UserId),
    System,
    Anonymous,
}

/// The first part of every action name skali itself writes. No module may
/// have one as its id, so that a module's entries cannot look like skali's
/// (a module's action names start with its id).
pub const PLATFORM_ACTION_PARTS: &[&str] = &[
    "admin",
    "group",
    "link",
    "login",
    "mcp",
    "scoped_role",
    "session",
    "settings",
    "theme",
    "tile",
    "user",
];

/// Writes one entry of skali's own. `action` is a dotted name such as
/// `login.succeeded`, whose first part is in [`PLATFORM_ACTION_PARTS`];
/// `target` is the kind and id of what the action was done to.
pub async fn record<'e>(
    executor: impl PgExecutor<'e>,
    actor: Actor,
    action: &str,
    target: Option<(&str, &str)>,
    details: serde_json::Value,
    ip: Option<IpAddr>,
) -> Result<(), sqlx::Error> {
    // Fails the test of a new entry whose first part is not reserved
    debug_assert!(
        action
            .split('.')
            .next()
            .is_some_and(|part| PLATFORM_ACTION_PARTS.contains(&part)),
        "add the first part of '{action}' to PLATFORM_ACTION_PARTS"
    );
    write(executor, actor, action, target, details, ip).await
}

/// Writes one entry, whoever's action it is: for a module's, which starts
/// with its id.
pub(crate) async fn write<'e>(
    executor: impl PgExecutor<'e>,
    actor: Actor,
    action: &str,
    target: Option<(&str, &str)>,
    details: serde_json::Value,
    ip: Option<IpAddr>,
) -> Result<(), sqlx::Error> {
    let (kind, user) = match actor {
        Actor::User(id) => ("user", Some(id)),
        Actor::System => ("system", None),
        Actor::Anonymous => ("anonymous", None),
    };
    sqlx::query(
        "INSERT INTO skali.audit_log
             (actor_kind, actor_user_id, action, target_kind, target_id, details, ip)
         VALUES ($1, $2, $3, $4, $5, $6, $7::text::inet)",
    )
    .bind(kind)
    .bind(user)
    .bind(action)
    .bind(target.map(|(kind, _)| kind))
    .bind(target.map(|(_, id)| id))
    .bind(details)
    .bind(ip.map(|ip| ip.to_string()))
    .execute(executor)
    .await?;
    Ok(())
}

/// Takes the email and display name of a deleted account out of the
/// entries already written. This is the one change the log ever sees
/// (ADR 0016).
pub(super) async fn erase_user(
    conn: &mut PgConnection,
    user: UserId,
    email: Option<&str>,
) -> Result<(), sqlx::Error> {
    let id = user.to_string();
    sqlx::query(
        "UPDATE skali.audit_log SET details = details - 'email' - 'display_name'
         WHERE (target_kind = 'user' AND target_id = $1) OR details->>'email' = $2",
    )
    .bind(&id)
    .bind(email)
    .execute(&mut *conn)
    .await?;
    // The one entry that names its target by email.
    sqlx::query(
        "UPDATE skali.audit_log SET target_id = $1
         WHERE action = 'admin.bootstrapped' AND target_kind = 'user' AND target_id = $2",
    )
    .bind(&id)
    .bind(email)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// What to read from the log.
#[derive(Debug, Default)]
pub struct Filter {
    /// An email: entries done by that account, or tried against it.
    pub user: Option<String>,
    pub action: Option<String>,
    /// Only entries older than this id.
    pub before: Option<i64>,
    pub limit: i64,
}

#[derive(Debug, Serialize)]
pub struct Entry {
    pub id: i64,
    pub at: DateTime<Utc>,
    pub actor_kind: String,
    pub actor_user_id: Option<UserId>,
    pub action: String,
    pub target_kind: Option<String>,
    pub target_id: Option<String>,
    pub details: serde_json::Value,
    pub ip: Option<String>,
}

/// The entries matching `filter`, newest first.
pub async fn list(pool: &PgPool, filter: &Filter) -> Result<Vec<Entry>, sqlx::Error> {
    let user = filter.user.as_deref().map(super::store::normalise_email);
    let rows = sqlx::query(
        "SELECT a.id, a.at, a.actor_kind, a.actor_user_id, a.action, a.target_kind,
                a.target_id, a.details, host(a.ip) AS ip
         FROM skali.audit_log a
         LEFT JOIN skali.users u ON u.id = a.actor_user_id
         WHERE ($1::text IS NULL OR u.email = $1 OR a.details->>'email' = $1)
           AND ($2::text IS NULL OR a.action = $2)
           AND ($3::bigint IS NULL OR a.id < $3)
         ORDER BY a.id DESC
         LIMIT $4",
    )
    .bind(user)
    .bind(&filter.action)
    .bind(filter.before)
    .bind(filter.limit)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .iter()
        .map(|row| Entry {
            id: row.get("id"),
            at: row.get("at"),
            actor_kind: row.get("actor_kind"),
            actor_user_id: row.get("actor_user_id"),
            action: row.get("action"),
            target_kind: row.get("target_kind"),
            target_id: row.get("target_id"),
            details: row.get("details"),
            ip: row.get("ip"),
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    // What keeps PLATFORM_ACTION_PARTS complete: a test of a new entry of
    // skali's with another first part fails here
    #[tokio::test]
    #[should_panic(expected = "PLATFORM_ACTION_PARTS")]
    async fn skali_cannot_write_an_action_whose_first_part_is_not_reserved() {
        let pool = PgPool::connect_lazy("postgres://nobody@127.0.0.1:1/none").unwrap();
        let details = serde_json::json!({});
        let _ = record(&pool, Actor::System, "billing.paid", None, details, None).await;
    }
}
