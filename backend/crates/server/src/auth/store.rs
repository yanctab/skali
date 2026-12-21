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

pub async fn any_admin(pool: &PgPool) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM skali.users WHERE is_admin)")
        .fetch_one(pool)
        .await
}

/// The id of the account for `email`, if there is one.
pub async fn find_user_id(pool: &PgPool, email: &str) -> Result<Option<UserId>, sqlx::Error> {
    sqlx::query_scalar("SELECT id FROM skali.users WHERE email = $1")
        .bind(normalise_email(email))
        .fetch_optional(pool)
        .await
}

pub struct Account {
    pub id: UserId,
    pub password_hash: Option<String>,
}

pub async fn find_by_email(pool: &PgPool, email: &str) -> Result<Option<Account>, sqlx::Error> {
    let row = sqlx::query(
        "SELECT u.id, c.hash FROM skali.users u
         LEFT JOIN skali.password_credentials c ON c.user_id = u.id
         WHERE u.email = $1 AND u.status = 'active'",
    )
    .bind(normalise_email(email))
    .fetch_optional(pool)
    .await?;
    Ok(row.map(|row| Account {
        id: row.get("id"),
        password_hash: row.get("hash"),
    }))
}

pub async fn set_password_hash(pool: &PgPool, user: UserId, hash: &str) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO skali.password_credentials (user_id, hash) VALUES ($1, $2)
         ON CONFLICT (user_id) DO UPDATE SET hash = EXCLUDED.hash, set_at = now()",
    )
    .bind(user)
    .bind(hash)
    .execute(pool)
    .await?;
    Ok(())
}

/// The user as the access rules see them.
pub async fn load_principal(
    pool: &PgPool,
    user: UserId,
) -> Result<Option<super::UserPrincipal>, sqlx::Error> {
    let row = sqlx::query(
        "SELECT id, email, display_name, is_admin FROM skali.users
         WHERE id = $1 AND status = 'active'",
    )
    .bind(user)
    .fetch_optional(pool)
    .await?;
    Ok(row.map(|row| super::UserPrincipal {
        id: row.get("id"),
        email: row.get("email"),
        display_name: row.get("display_name"),
        is_admin: row.get("is_admin"),
    }))
}
