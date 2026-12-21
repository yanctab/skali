//! The audit log: who did what, when and from where. It never holds
//! passwords, session ids or link secrets.

use std::net::IpAddr;

use sqlx::PgPool;

use super::store::UserId;

/// Who did the thing that is logged.
#[derive(Debug, Clone, Copy)]
pub enum Actor {
    User(UserId),
    #[allow(dead_code)]
    System,
    Anonymous,
}

/// Writes one entry. `action` is a dotted name such as `login.succeeded`;
/// `target` is the kind and id of what the action was done to.
pub async fn record(
    pool: &PgPool,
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
    .execute(pool)
    .await?;
    Ok(())
}
