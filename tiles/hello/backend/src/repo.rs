//! The queries of the `hello` tile. Its tables are in the schema `hello`.

use skali_module_api::sqlx::{self, PgPool};

/// The text of the newest greeting, if any was set.
pub async fn latest(db: &PgPool) -> Result<Option<String>, sqlx::Error> {
    sqlx::query_scalar("SELECT text FROM hello.greeting ORDER BY id DESC LIMIT 1")
        .fetch_optional(db)
        .await
}

/// Adds a greeting; it becomes the newest.
pub async fn add(db: &PgPool, text: &str) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO hello.greeting (id, text)
         SELECT coalesce(max(id), 0) + 1, $1 FROM hello.greeting",
    )
    .bind(text)
    .execute(db)
    .await?;
    Ok(())
}
