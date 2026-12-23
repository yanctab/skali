//! The MCP settings an admin keeps for skali's `/mcp` (ADR 0020 §4).

use std::net::IpAddr;

use serde::{Deserialize, Serialize};
use sqlx::{PgPool, Row};

use crate::auth::store::UserId;

#[derive(Debug, Serialize)]
pub struct McpSettings {
    pub enabled: bool,
    pub anonymous: bool,
}

/// What is left out stays as it is.
#[derive(Debug, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct McpSettingsChange {
    pub enabled: Option<bool>,
    pub anonymous: Option<bool>,
}

pub async fn load(pool: &PgPool) -> Result<McpSettings, sqlx::Error> {
    let row = sqlx::query("SELECT enabled, anonymous FROM skali.mcp_settings")
        .fetch_one(pool)
        .await?;
    Ok(McpSettings {
        enabled: row.try_get("enabled")?,
        anonymous: row.try_get("anonymous")?,
    })
}

pub async fn change(
    pool: &PgPool,
    _actor: UserId,
    change: &McpSettingsChange,
    _ip: Option<IpAddr>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE skali.mcp_settings SET enabled = COALESCE($1, enabled),
             anonymous = COALESCE($2, anonymous)",
    )
    .bind(change.enabled)
    .bind(change.anonymous)
    .execute(pool)
    .await?;
    Ok(())
}
