//! The accounts in the database.

use sqlx::{PgPool, Row};

pub type UserId = i64;

/// Emails match regardless of case and surrounding spaces.
pub fn normalise_email(email: &str) -> String {
    email.trim().to_lowercase()
}

/// The account for `email`, created when it does not exist yet. The
/// display name defaults to the part of the email before `@`.
pub async fn create_or_get_user(
    pool: &PgPool,
    email: &str,
    name: Option<&str>,
) -> Result<UserId, sqlx::Error> {
    let raw = email;
    let email = normalise_email(email);
    let name = name
        .map(str::to_string)
        .unwrap_or_else(|| raw.trim().split('@').next().unwrap_or("").to_string());
    let row = sqlx::query(
        "INSERT INTO skali.users (email, display_name) VALUES ($1, $2)
         ON CONFLICT (email) DO UPDATE SET email = EXCLUDED.email
         RETURNING id",
    )
    .bind(&email)
    .bind(&name)
    .fetch_one(pool)
    .await?;
    Ok(row.get("id"))
}

pub async fn set_admin(pool: &PgPool, user: UserId) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE skali.users SET is_admin = true, updated_at = now() WHERE id = $1")
        .bind(user)
        .execute(pool)
        .await?;
    Ok(())
}
