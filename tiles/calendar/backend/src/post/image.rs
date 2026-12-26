//! The pictures of the weekend post: what kind a file is, and the stored
//! background and sample.

use skali_module_api::sqlx::{self, PgPool};

/// The most a picture may weigh: 5 MB.
pub const MAX_BYTES: usize = 5 * 1024 * 1024;

/// The media type the content is, by its first bytes. The name a file came
/// with says nothing, and SVG is none of these: it can carry script. A copy
/// from the server's images.rs, which a tile may not depend on.
pub fn content_type(bytes: &[u8]) -> Option<&'static str> {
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

/// Puts the background in the place of the one there was.
pub async fn set_background(
    db: &PgPool,
    content_type: &str,
    bytes: &[u8],
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO calendar.post_image (kind, bytes, content_type, size)
         VALUES ('background', $1, $2, $3)
         ON CONFLICT (kind) DO UPDATE
         SET bytes = $1, content_type = $2, size = $3, updated_at = now()",
    )
    .bind(bytes)
    .bind(content_type)
    .bind(bytes.len() as i32)
    .execute(db)
    .await?;
    Ok(())
}

/// Puts the sample, a PNG, in the place of the one there was.
pub async fn set_sample(db: &PgPool, bytes: &[u8]) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO calendar.post_image (kind, bytes, content_type, size)
         VALUES ('sample', $1, 'image/png', $2)
         ON CONFLICT (kind) DO UPDATE
         SET bytes = $1, content_type = 'image/png', size = $2, updated_at = now()",
    )
    .bind(bytes)
    .bind(bytes.len() as i32)
    .execute(db)
    .await?;
    Ok(())
}

pub struct Image {
    pub content_type: String,
    pub bytes: Vec<u8>,
}

/// The stored background, or `None` when there is none.
pub async fn background(db: &PgPool) -> Result<Option<Image>, sqlx::Error> {
    stored(db, "background").await
}

/// The stored sample, or `None` when none has been saved.
pub async fn sample(db: &PgPool) -> Result<Option<Image>, sqlx::Error> {
    stored(db, "sample").await
}

async fn stored(db: &PgPool, kind: &str) -> Result<Option<Image>, sqlx::Error> {
    let row: Option<(String, Vec<u8>)> =
        sqlx::query_as("SELECT content_type, bytes FROM calendar.post_image WHERE kind = $1")
            .bind(kind)
            .fetch_optional(db)
            .await?;
    Ok(row.map(|(content_type, bytes)| Image {
        content_type,
        bytes,
    }))
}
