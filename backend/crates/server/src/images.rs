//! The images an admin uploads for the panel's look (ADR 0017 §4). The
//! platform stores them in the database and serves them itself.

use std::net::IpAddr;

use sqlx::PgPool;

use crate::auth::audit::{self, Actor};
use crate::auth::store::UserId;

/// Which of the panel's images; there is at most one of each.
#[derive(Debug, Clone, Copy)]
pub enum ImageKind {
    Logo,
    Background,
}

impl ImageKind {
    /// The name of the kind, in the database and in the addresses.
    fn name(self) -> &'static str {
        match self {
            ImageKind::Logo => "logo",
            ImageKind::Background => "background",
        }
    }

    /// The most an image of the kind may weigh: 1 MB a logo, 2 MB a background.
    pub fn max_bytes(self) -> usize {
        match self {
            ImageKind::Logo => 1024 * 1024,
            ImageKind::Background => 2 * 1024 * 1024,
        }
    }
}

/// The media type the content is, by its first bytes. The name a file came
/// with says nothing, and SVG is none of these: it can carry script.
fn content_type(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("image/png")
    } else if bytes.starts_with(b"\xff\xd8\xff") {
        Some("image/jpeg")
    } else if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
        Some("image/webp")
    } else {
        None
    }
}

#[derive(Debug)]
pub enum ImageError {
    TooLarge,
    UnsupportedType,
    Database(sqlx::Error),
}

impl From<sqlx::Error> for ImageError {
    fn from(error: sqlx::Error) -> Self {
        ImageError::Database(error)
    }
}

pub struct Image {
    pub content_type: String,
    pub bytes: Vec<u8>,
}

/// Puts the image in the place of the one of its kind there was.
pub async fn set(
    pool: &PgPool,
    kind: ImageKind,
    actor: UserId,
    bytes: &[u8],
    ip: Option<IpAddr>,
) -> Result<(), ImageError> {
    if bytes.len() > kind.max_bytes() {
        return Err(ImageError::TooLarge);
    }
    let content_type = content_type(bytes).ok_or(ImageError::UnsupportedType)?;
    sqlx::query(
        "INSERT INTO skali.images (kind, bytes, content_type, size)
         VALUES ($4, $1, $2, $3)
         ON CONFLICT (kind) DO UPDATE
         SET bytes = $1, content_type = $2, size = $3, updated_at = now()",
    )
    .bind(bytes)
    .bind(content_type)
    .bind(bytes.len() as i32)
    .bind(kind.name())
    .execute(pool)
    .await?;
    let action = format!("theme.{}_set", kind.name());
    record(pool, actor, &action, content_type, bytes.len(), ip).await?;
    Ok(())
}

/// Says what kind of image it was and how big, never the bytes.
async fn record(
    pool: &PgPool,
    actor: UserId,
    action: &str,
    content_type: &str,
    size: usize,
    ip: Option<IpAddr>,
) -> Result<(), sqlx::Error> {
    let details = serde_json::json!({ "content_type": content_type, "size": size });
    audit::record(pool, Actor::User(actor), action, None, details, ip).await
}

pub async fn load(pool: &PgPool, kind: ImageKind) -> Result<Option<Image>, sqlx::Error> {
    let row: Option<(String, Vec<u8>)> =
        sqlx::query_as("SELECT content_type, bytes FROM skali.images WHERE kind = $1")
            .bind(kind.name())
            .fetch_optional(pool)
            .await?;
    Ok(row.map(|(content_type, bytes)| Image {
        content_type,
        bytes,
    }))
}

/// Where the image is served, with its version, or `None` when there is none.
pub async fn url(pool: &PgPool, kind: ImageKind) -> Result<Option<String>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT '/api/images/' || kind || '?v=' || (extract(epoch FROM updated_at) * 1000000)::bigint
         FROM skali.images WHERE kind = $1",
    )
    .bind(kind.name())
    .fetch_optional(pool)
    .await
}

/// Takes the image away. Nothing is recorded when there was none.
pub async fn remove(
    pool: &PgPool,
    kind: ImageKind,
    actor: UserId,
    ip: Option<IpAddr>,
) -> Result<(), sqlx::Error> {
    let removed: Option<(String, i32)> =
        sqlx::query_as("DELETE FROM skali.images WHERE kind = $1 RETURNING content_type, size")
            .bind(kind.name())
            .fetch_optional(pool)
            .await?;
    if let Some((content_type, size)) = removed {
        let size = size as usize;
        let action = format!("theme.{}_removed", kind.name());
        record(pool, actor, &action, &content_type, size, ip).await?;
    }
    Ok(())
}
