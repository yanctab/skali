//! The MCP settings an admin keeps for skali's `/mcp` (ADR 0020 §4).

use std::net::IpAddr;
use std::ops::RangeInclusive;

use serde::{Deserialize, Serialize};
use sqlx::{PgPool, Row};

use crate::auth::audit::{self, Actor};
use crate::auth::store::UserId;
use crate::PanelLayout;

/// What `requests_per_minute` may be set to.
const REQUESTS_PER_MINUTE: RangeInclusive<i32> = 10..=600;

#[derive(Debug, Serialize)]
pub struct McpSettings {
    pub enabled: bool,
    pub anonymous: bool,
    /// `None` is the panel's name.
    pub server_name: Option<String>,
    /// `None` is the template.
    pub instructions: Option<String>,
    /// What one address may ask of `/mcp`.
    pub requests_per_minute: i32,
}

impl McpSettings {
    /// The name a client is given: the admin's, or else the panel's.
    pub fn effective_name<'a>(&'a self, layout: &'a PanelLayout) -> &'a str {
        self.server_name.as_deref().unwrap_or(&layout.name)
    }

    /// The instructions a client is given: the admin's, or else the template
    /// for the server `name`.
    pub fn effective_instructions(&self, name: &str) -> String {
        self.instructions
            .clone()
            .unwrap_or_else(|| default_instructions(name))
    }
}

pub fn default_instructions(name: &str) -> String {
    format!(
        "This is the skali of {name}. Use `search_context` to find what it knows: \
         its library holds web pages and uploaded documents. Always give the source: \
         the URL, or without one the document's title and the date it was changed. \
         Say when a page is stale, and do not repeat people's names."
    )
}

/// What is left out stays as it is.
#[derive(Debug, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct McpSettingsChange {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub enabled: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub anonymous: Option<bool>,
    /// Empty goes back to the panel's name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub server_name: Option<String>,
    /// Empty goes back to the template.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub instructions: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub requests_per_minute: Option<i32>,
}

pub async fn load(pool: &PgPool) -> Result<McpSettings, sqlx::Error> {
    let row = sqlx::query(
        "SELECT enabled, anonymous, server_name, instructions, requests_per_minute
         FROM skali.mcp_settings",
    )
    .fetch_one(pool)
    .await?;
    Ok(McpSettings {
        enabled: row.try_get("enabled")?,
        anonymous: row.try_get("anonymous")?,
        server_name: row.try_get("server_name")?,
        instructions: row.try_get("instructions")?,
        requests_per_minute: row.try_get("requests_per_minute")?,
    })
}

#[derive(Debug)]
pub enum ChangeError {
    RequestsPerMinuteOutOfRange,
    Database(sqlx::Error),
}

impl From<sqlx::Error> for ChangeError {
    fn from(error: sqlx::Error) -> Self {
        ChangeError::Database(error)
    }
}

/// A change with a value that is refused stores nothing.
pub async fn change(
    pool: &PgPool,
    actor: UserId,
    change: &McpSettingsChange,
    ip: Option<IpAddr>,
) -> Result<(), ChangeError> {
    let limit = change.requests_per_minute;
    if limit.is_some_and(|limit| !REQUESTS_PER_MINUTE.contains(&limit)) {
        return Err(ChangeError::RequestsPerMinuteOutOfRange);
    }
    sqlx::query(
        "UPDATE skali.mcp_settings SET enabled = COALESCE($1, enabled),
             anonymous = COALESCE($2, anonymous),
             server_name = CASE WHEN $3 IS NULL THEN server_name ELSE NULLIF($3, '') END,
             instructions = CASE WHEN $4 IS NULL THEN instructions ELSE NULLIF($4, '') END,
             requests_per_minute = COALESCE($5, requests_per_minute)",
    )
    .bind(change.enabled)
    .bind(change.anonymous)
    .bind(change.server_name.as_deref().map(str::trim))
    .bind(change.instructions.as_deref().map(str::trim))
    .bind(change.requests_per_minute)
    .execute(pool)
    .await?;
    let details = serde_json::json!(change);
    if details != serde_json::json!({}) {
        let action = "mcp.settings.updated";
        audit::record(pool, Actor::User(actor), action, None, details, ip).await?;
    }
    Ok(())
}
