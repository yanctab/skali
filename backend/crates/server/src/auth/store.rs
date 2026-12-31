//! The accounts in the database.

use std::collections::HashMap;
use std::panic::AssertUnwindSafe;

use chrono::{DateTime, Utc};
use futures_util::FutureExt;
use serde::Serialize;
use skali_module_api::{Language, ListedUser, UserStatus};
use sqlx::{PgPool, Row};

pub type UserId = i64;

/// Emails match regardless of case and surrounding spaces.
pub fn normalise_email(email: &str) -> String {
    email.trim().to_lowercase()
}

/// The given name, or the part of the email before `@`.
fn display_name_for(email: &str, name: Option<&str>) -> String {
    name.map(str::to_string)
        .unwrap_or_else(|| email.trim().split('@').next().unwrap_or("").to_string())
}

/// The account for `email`, created when it does not exist yet. The
/// display name defaults to the part of the email before `@`.
pub async fn create_or_get_user(
    pool: &PgPool,
    email: &str,
    name: Option<&str>,
) -> Result<UserId, sqlx::Error> {
    let name = display_name_for(email, name);
    let email = normalise_email(email);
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

/// A display name for each of these ids. An id with no account gets a label
/// in `language` (ADR 0032): a deleted account keeps none of its names
/// (ADR 0016).
pub async fn display_names(
    pool: &PgPool,
    ids: &[UserId],
    language: Language,
) -> Result<HashMap<UserId, String>, sqlx::Error> {
    let rows = sqlx::query(
        "SELECT asked.id, coalesce(u.display_name, $2) AS display_name
         FROM unnest($1) AS asked(id) LEFT JOIN skali.users u ON u.id = asked.id",
    )
    .bind(ids)
    .bind(language.pick("a deleted account", "ett raderat konto"))
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|row| (row.get("id"), row.get("display_name")))
        .collect())
}

pub async fn set_admin(pool: &PgPool, user: UserId) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE skali.users SET is_admin = true, updated_at = now()
         WHERE id = $1 AND status <> 'deleted'",
    )
    .bind(user)
    .execute(pool)
    .await?;
    Ok(())
}

/// What changing an account came to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    Done,
    /// There is no such account.
    NotFound,
    /// The account is the only active admin; nothing was changed.
    LastAdmin,
    /// The account is registered, without an address: it cannot be an
    /// admin, disabled or given a password (ADR 0037); nothing was changed.
    Registered,
}

/// Whether the account is registered, holding its row until the
/// transaction ends.
async fn is_registered(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    user: UserId,
) -> Result<bool, sqlx::Error> {
    let status: Option<String> =
        sqlx::query_scalar("SELECT status FROM skali.users WHERE id = $1 FOR UPDATE")
            .bind(user)
            .fetch_optional(&mut **tx)
            .await?;
    Ok(status.as_deref() == Some("registered"))
}

/// The address of each of these users who gets mail: invited or active.
pub async fn user_addresses(
    pool: &PgPool,
    users: &[UserId],
) -> Result<std::collections::HashMap<UserId, String>, sqlx::Error> {
    let rows: Vec<(UserId, String)> = sqlx::query_as(
        "SELECT id, email FROM skali.users
         WHERE id = ANY($1) AND status IN ('invited', 'active') AND email IS NOT NULL",
    )
    .bind(users)
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().collect())
}

/// The addresses of the active admins, by user id.
pub async fn admin_addresses(pool: &PgPool) -> Result<Vec<String>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT email FROM skali.users WHERE is_admin AND status = 'active' ORDER BY id",
    )
    .fetch_all(pool)
    .await
}

/// Locks the active admins, in a fixed order so that concurrent changes
/// queue up instead of deadlocking, and says whether `user` is the only one.
async fn is_last_admin(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    user: UserId,
) -> Result<bool, sqlx::Error> {
    let admins: Vec<UserId> = sqlx::query_scalar(
        "SELECT id FROM skali.users WHERE is_admin AND status = 'active'
         ORDER BY id FOR UPDATE",
    )
    .fetch_all(&mut **tx)
    .await?;
    Ok(admins == [user])
}

/// What deleting an account came to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Erasure {
    Done,
    /// There is no such account, or it is already deleted.
    NotFound,
    /// The account is the only active admin; nothing was changed.
    LastAdmin,
    /// The account is the actor's own; nothing was changed.
    OwnAccount,
    /// The module with this id could not remove what it holds about the
    /// person; nothing was changed.
    ModuleFailed(String),
}

/// Deletes an account as ADR 0016 says: the row stays, without personal
/// data, and everything else that is about the person goes. Every table
/// that holds user data is handled here, and each module of the build handles
/// its own, inside the caller's transaction. Unless the answer is `Done` the
/// caller does not commit it.
pub async fn erase_account(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    modules: &[skali_module_api::Module],
    actor: UserId,
    user: UserId,
) -> Result<Erasure, sqlx::Error> {
    if actor == user {
        return Ok(Erasure::OwnAccount);
    }
    let last_admin = is_last_admin(tx, user).await?;
    // Locking the row makes a second deletion, and every write that
    // checks the status, wait for this one.
    let email: Option<Option<String>> = sqlx::query_scalar(
        "SELECT email FROM skali.users WHERE id = $1 AND status <> 'deleted' FOR UPDATE",
    )
    .bind(user)
    .fetch_optional(&mut **tx)
    .await?;
    let Some(email) = email else {
        return Ok(Erasure::NotFound);
    };
    if last_admin {
        return Ok(Erasure::LastAdmin);
    }
    if let Some(module) = forget_in_modules(tx, modules, user).await? {
        return Ok(Erasure::ModuleFailed(module));
    }
    for statement in [
        "UPDATE skali.users SET status = 'deleted', deleted_at = now(), updated_at = now(),
             email = NULL, display_name = NULL, is_admin = false, last_login_at = NULL
         WHERE id = $1",
        "DELETE FROM skali.password_credentials WHERE user_id = $1",
        "DELETE FROM skali.sessions WHERE user_id = $1",
        "DELETE FROM skali.one_time_links WHERE user_id = $1",
        "DELETE FROM skali.group_members WHERE user_id = $1",
        "DELETE FROM skali.scoped_roles WHERE user_id = $1",
        "DELETE FROM skali.tile_grants WHERE user_id = $1",
    ] {
        sqlx::query(statement).bind(user).execute(&mut **tx).await?;
    }
    if let Some(email) = &email {
        super::throttle::forget_account(&mut **tx, email).await?;
    }
    super::audit::erase_user(tx, user, email.as_deref()).await?;
    Ok(Erasure::Done)
}

/// Runs the deletion hook of every module that declares one, each with its
/// schema as search path (ADR 0037 §5). Gives the module that failed, if one
/// did.
async fn forget_in_modules(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    modules: &[skali_module_api::Module],
    user: UserId,
) -> Result<Option<String>, sqlx::Error> {
    for module in modules {
        let Some(hook) = &module.user_deleted else {
            continue;
        };
        sqlx::query("SELECT set_config('search_path', quote_ident($1), true)")
            .bind(&module.id)
            .execute(&mut **tx)
            .await?;
        let ran = AssertUnwindSafe(hook.run(tx, user)).catch_unwind().await;
        let why = match ran {
            Ok(Ok(())) => continue,
            Ok(Err(error)) => error,
            Err(_) => "it panicked".to_string(),
        };
        tracing::error!(
            module = %module.id,
            user,
            error = %why,
            "nothing was deleted: a module failed to remove what it holds about the user"
        );
        return Ok(Some(module.id.clone()));
    }
    sqlx::query("SET LOCAL search_path TO DEFAULT")
        .execute(&mut **tx)
        .await?;
    Ok(None)
}

/// Sets or clears the admin flag. Clearing it on the only active admin
/// is refused.
pub async fn set_admin_flag(
    pool: &PgPool,
    user: UserId,
    is_admin: bool,
) -> Result<Change, sqlx::Error> {
    let mut tx = pool.begin().await?;
    if !is_admin && is_last_admin(&mut tx, user).await? {
        return Ok(Change::LastAdmin);
    }
    if is_registered(&mut tx, user).await? {
        return Ok(Change::Registered);
    }
    let done = sqlx::query(
        "UPDATE skali.users SET is_admin = $2, updated_at = now()
             WHERE id = $1 AND status <> 'deleted'",
    )
    .bind(user)
    .bind(is_admin)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(if done.rows_affected() == 1 {
        Change::Done
    } else {
        Change::NotFound
    })
}

/// An invited account becomes active once its owner has set a password.
pub async fn activate(pool: &PgPool, user: UserId) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE skali.users SET status = 'active', updated_at = now()
         WHERE id = $1 AND status = 'invited'",
    )
    .bind(user)
    .execute(pool)
    .await?;
    Ok(())
}

/// Whether an account may log in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Active,
    Disabled,
}

impl Status {
    pub fn as_str(self) -> &'static str {
        match self {
            Status::Active => "active",
            Status::Disabled => "disabled",
        }
    }
}

/// Sets the status of an account. Enabling an account that has no
/// password returns it to `invited`. Disabling the only active admin is
/// refused.
pub async fn set_status(
    pool: &PgPool,
    user: UserId,
    status: Status,
) -> Result<Change, sqlx::Error> {
    let mut tx = pool.begin().await?;
    if status == Status::Disabled && is_last_admin(&mut tx, user).await? {
        return Ok(Change::LastAdmin);
    }
    if is_registered(&mut tx, user).await? {
        return Ok(Change::Registered);
    }
    let done = sqlx::query(
        "UPDATE skali.users SET updated_at = now(),
             status = CASE
                 WHEN $2 = 'active' AND NOT EXISTS (
                     SELECT 1 FROM skali.password_credentials WHERE user_id = $1
                 ) THEN 'invited'
                 ELSE $2
             END
         WHERE id = $1 AND status <> 'deleted'",
    )
    .bind(user)
    .bind(status.as_str())
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(if done.rows_affected() == 1 {
        Change::Done
    } else {
        Change::NotFound
    })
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
        "INSERT INTO skali.password_credentials (user_id, hash)
         SELECT id, $2 FROM skali.users
         WHERE id = $1 AND status NOT IN ('registered', 'deleted') FOR SHARE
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
    let Some(row) = row else {
        return Ok(None);
    };
    let groups = sqlx::query_scalar(
        "SELECT g.name FROM skali.groups g
         JOIN skali.group_members m ON m.group_id = g.id
         WHERE m.user_id = $1 ORDER BY g.name",
    )
    .bind(user)
    .fetch_all(pool)
    .await?;
    let scoped_roles = scoped_roles_of(pool, user).await?;
    Ok(Some(super::UserPrincipal {
        id: row.get("id"),
        email: row.get("email"),
        display_name: row.get("display_name"),
        is_admin: row.get("is_admin"),
        groups,
        scoped_roles,
    }))
}

/// The scoped roles of a user, in a stable order.
async fn scoped_roles_of(
    pool: &PgPool,
    user: UserId,
) -> Result<Vec<super::ScopedRole>, sqlx::Error> {
    let rows = sqlx::query(
        "SELECT role, scope_type, scope_id FROM skali.scoped_roles
         WHERE user_id = $1 ORDER BY role, scope_type, scope_id",
    )
    .bind(user)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .iter()
        .map(|row| super::ScopedRole {
            role: row.get("role"),
            scope_type: row.get("scope_type"),
            scope_id: row.get("scope_id"),
        })
        .collect())
}

/// Takes a scoped role from a user; NotFound when the user did not have it.
pub async fn remove_scoped_role(
    pool: &PgPool,
    user: UserId,
    role: &super::ScopedRole,
) -> Result<Change, sqlx::Error> {
    let removed = sqlx::query(
        "DELETE FROM skali.scoped_roles
         WHERE user_id = $1 AND role = $2 AND scope_type = $3 AND scope_id = $4",
    )
    .bind(user)
    .bind(&role.role)
    .bind(&role.scope_type)
    .bind(&role.scope_id)
    .execute(pool)
    .await?
    .rows_affected();
    Ok(if removed == 0 {
        Change::NotFound
    } else {
        Change::Done
    })
}

/// Gives a user a scoped role; giving it twice keeps one. NotFound when
/// there is no such user.
pub async fn assign_scoped_role(
    pool: &PgPool,
    user: UserId,
    role: &super::ScopedRole,
) -> Result<Change, sqlx::Error> {
    if !user_exists(pool, user).await? {
        return Ok(Change::NotFound);
    }
    sqlx::query(
        "INSERT INTO skali.scoped_roles (user_id, role, scope_type, scope_id)
         SELECT id, $2, $3, $4 FROM skali.users
         WHERE id = $1 AND status <> 'deleted' FOR SHARE
         ON CONFLICT DO NOTHING",
    )
    .bind(user)
    .bind(&role.role)
    .bind(&role.scope_type)
    .bind(&role.scope_id)
    .execute(pool)
    .await?;
    Ok(Change::Done)
}

/// An account as the admin sees it in the list of users.
#[derive(Debug, Serialize)]
pub struct UserSummary {
    pub id: UserId,
    /// None for a registered user (ADR 0037).
    pub email: Option<String>,
    pub display_name: String,
    pub is_admin: bool,
    pub status: String,
    pub groups: Vec<String>,
    pub scoped_roles: Vec<super::ScopedRole>,
    /// When the account was added: what tells two registered users of the same
    /// name apart.
    pub created_at: DateTime<Utc>,
    /// Whether a password was ever set. Not the same as having logged in: a
    /// redeemed link sets one and records no login.
    pub has_password: bool,
    pub last_login_at: Option<DateTime<Utc>>,
}

/// Every account that is not deleted, as a tile sees it (ADR 0037 §4).
/// Those whose name has `like` in it, ignoring case and extra spaces, come
/// first; each part is by name.
pub async fn listed_users(
    pool: &PgPool,
    like: Option<&str>,
) -> Result<Vec<ListedUser>, sqlx::Error> {
    let plain = |name: &str| {
        let words: Vec<&str> = name.split_whitespace().collect();
        words.join(" ").to_lowercase()
    };
    let rows = sqlx::query(
        "SELECT id, display_name, status, created_at FROM skali.users WHERE status <> 'deleted'",
    )
    .fetch_all(pool)
    .await?;
    let mut users: Vec<ListedUser> = rows
        .iter()
        .map(|row| ListedUser {
            id: row.get("id"),
            name: row.get("display_name"),
            status: match row.get("status") {
                "registered" => UserStatus::Registered,
                "invited" => UserStatus::Invited,
                "active" => UserStatus::Active,
                // Whatever else there is may not log in
                _ => UserStatus::Disabled,
            },
            added: row.get("created_at"),
        })
        .collect();
    let wanted = like.map(plain).filter(|like| !like.is_empty());
    users.sort_by_cached_key(|user| {
        let name = plain(&user.name);
        let other = !wanted.as_ref().is_some_and(|like| name.contains(like));
        (other, name, user.id)
    });
    Ok(users)
}

/// Those of [`listed_users`] who have `tile` through a grant of their own,
/// of a group or of all logged-in users. The admin flag and a public grant
/// give nobody a place in it.
pub async fn users_holding(pool: &PgPool, tile: &str) -> Result<Vec<ListedUser>, sqlx::Error> {
    let holders: std::collections::HashSet<UserId> = sqlx::query_scalar(
        "SELECT u.id FROM skali.users u WHERE EXISTS (
             SELECT 1 FROM skali.tile_grants t
             LEFT JOIN skali.group_members m ON m.group_id = t.group_id
             WHERE t.tile_id = $1
               AND (t.grantee_kind = 'logged_in' OR t.user_id = u.id OR m.user_id = u.id))",
    )
    .bind(tile)
    .fetch_all(pool)
    .await?
    .into_iter()
    .collect();
    let mut users = listed_users(pool, None).await?;
    users.retain(|user| holders.contains(&user.id));
    Ok(users)
}

/// Creates an account in status `invited`; `None` when the email is taken.
pub async fn invite_user(
    pool: &PgPool,
    email: &str,
    name: Option<&str>,
    actor: UserId,
) -> Result<Option<UserSummary>, sqlx::Error> {
    let display_name = display_name_for(email, name);
    let row = sqlx::query(
        "INSERT INTO skali.users (email, display_name, status, created_by)
         VALUES ($1, $2, 'invited', $3)
         ON CONFLICT (email) DO NOTHING
         RETURNING id, email, display_name, is_admin, status, created_at, last_login_at",
    )
    .bind(normalise_email(email))
    .bind(display_name)
    .bind(actor)
    .fetch_optional(pool)
    .await?;
    match row {
        Some(row) => Ok(Some(summary_of(pool, &row).await?)),
        None => Ok(None),
    }
}

/// Creates an account in status `registered`: a name and no address
/// (ADR 0037).
pub async fn register_user(
    pool: &PgPool,
    name: &str,
    actor: UserId,
) -> Result<UserSummary, sqlx::Error> {
    let row = sqlx::query(
        "INSERT INTO skali.users (display_name, status, created_by)
         VALUES ($1, 'registered', $2)
         RETURNING id, email, display_name, is_admin, status, created_at, last_login_at",
    )
    .bind(name)
    .bind(actor)
    .fetch_one(pool)
    .await?;
    summary_of(pool, &row).await
}

/// What changing an account's address did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AddressChange {
    /// A registered user got an address and is now invited.
    Added,
    /// An invited user got another one.
    Changed,
    /// An invited user lost it and is registered again.
    Removed,
}

/// Why an account's address was not changed.
#[derive(Debug)]
pub enum AddressError {
    /// There is no such account.
    NotFound,
    /// Only a registered or invited account's address can be changed.
    Fixed,
    /// There is no address to take away.
    Registered,
    /// Another account has the address.
    Taken,
    /// An admin cannot be registered, and so keeps an address.
    AdminNeedsAddress,
    Database(sqlx::Error),
}

impl From<sqlx::Error> for AddressError {
    fn from(error: sqlx::Error) -> Self {
        AddressError::Database(error)
    }
}

/// Gives a registered or invited account this address, or with `None`
/// takes it away (ADR 0037 §2), and cancels every link issued before.
pub async fn set_address(
    pool: &PgPool,
    actor: UserId,
    user: UserId,
    email: Option<&str>,
) -> Result<AddressChange, AddressError> {
    let mut tx = pool.begin().await?;
    let row = sqlx::query(
        "SELECT status, is_admin FROM skali.users
         WHERE id = $1 AND status <> 'deleted' FOR UPDATE",
    )
    .bind(user)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(AddressError::NotFound)?;
    let change = match (row.get::<&str, _>("status"), email) {
        ("registered", Some(_)) => AddressChange::Added,
        ("registered", None) => return Err(AddressError::Registered),
        ("invited", Some(_)) => AddressChange::Changed,
        ("invited", None) if row.get("is_admin") => return Err(AddressError::AdminNeedsAddress),
        ("invited", None) => AddressChange::Removed,
        _ => return Err(AddressError::Fixed),
    };
    let updated = sqlx::query(
        "UPDATE skali.users SET email = $2, updated_at = now(), updated_by = $3,
             status = CASE WHEN $2::text IS NULL THEN 'registered' ELSE 'invited' END
         WHERE id = $1",
    )
    .bind(user)
    .bind(email.map(normalise_email))
    .bind(actor)
    .execute(&mut *tx)
    .await;
    match updated {
        Err(sqlx::Error::Database(error)) if error.is_unique_violation() => {
            return Err(AddressError::Taken)
        }
        other => other?,
    };
    sqlx::query(
        "UPDATE skali.one_time_links SET cancelled_at = now()
         WHERE user_id = $1 AND used_at IS NULL AND cancelled_at IS NULL",
    )
    .bind(user)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(change)
}

/// The account as the admin sees it; `None` when there is none.
pub async fn summary(pool: &PgPool, user: UserId) -> Result<Option<UserSummary>, sqlx::Error> {
    let row = sqlx::query(
        "SELECT id, email, display_name, is_admin, status, created_at, last_login_at
         FROM skali.users WHERE id = $1 AND status <> 'deleted'",
    )
    .bind(user)
    .fetch_optional(pool)
    .await?;
    match row {
        Some(row) => Ok(Some(summary_of(pool, &row).await?)),
        None => Ok(None),
    }
}

/// The names of the groups a user is a member of, in a stable order.
pub(crate) async fn groups_of(pool: &PgPool, user: UserId) -> Result<Vec<String>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT g.name FROM skali.groups g
         JOIN skali.group_members m ON m.group_id = g.id
         WHERE m.user_id = $1 ORDER BY g.name",
    )
    .bind(user)
    .fetch_all(pool)
    .await
}

async fn summary_of(
    pool: &PgPool,
    row: &sqlx::postgres::PgRow,
) -> Result<UserSummary, sqlx::Error> {
    let id: UserId = row.get("id");
    Ok(UserSummary {
        id,
        email: row.get("email"),
        display_name: row.get("display_name"),
        is_admin: row.get("is_admin"),
        status: row.get("status"),
        groups: groups_of(pool, id).await?,
        scoped_roles: scoped_roles_of(pool, id).await?,
        created_at: row.get("created_at"),
        has_password: sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM skali.password_credentials WHERE user_id = $1)",
        )
        .bind(id)
        .fetch_one(pool)
        .await?,
        last_login_at: row.get("last_login_at"),
    })
}

/// The admin flag of an account; `None` when there is no such account.
pub async fn admin_flag(pool: &PgPool, user: UserId) -> Result<Option<bool>, sqlx::Error> {
    sqlx::query_scalar("SELECT is_admin FROM skali.users WHERE id = $1 AND status <> 'deleted'")
        .bind(user)
        .fetch_optional(pool)
        .await
}

/// The status of an account; `None` when there is no such account.
pub async fn status_of(pool: &PgPool, user: UserId) -> Result<Option<String>, sqlx::Error> {
    sqlx::query_scalar("SELECT status FROM skali.users WHERE id = $1 AND status <> 'deleted'")
        .bind(user)
        .fetch_optional(pool)
        .await
}

pub async fn user_exists(pool: &PgPool, user: UserId) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM skali.users WHERE id = $1 AND status <> 'deleted')",
    )
    .bind(user)
    .fetch_one(pool)
    .await
}

/// Every account, by email.
pub async fn list_users(pool: &PgPool) -> Result<Vec<UserSummary>, sqlx::Error> {
    let rows = sqlx::query(
        "SELECT id, email, display_name, is_admin, status, created_at, last_login_at
         FROM skali.users WHERE status <> 'deleted' ORDER BY email",
    )
    .fetch_all(pool)
    .await?;
    let mut users = Vec::with_capacity(rows.len());
    for row in &rows {
        users.push(summary_of(pool, row).await?);
    }
    Ok(users)
}

pub async fn record_login(
    pool: &PgPool,
    user: UserId,
    now: DateTime<Utc>,
) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE skali.users SET last_login_at = $2 WHERE id = $1 AND status <> 'deleted'")
        .bind(user)
        .bind(now)
        .execute(pool)
        .await?;
    Ok(())
}

/// A group of users, as the admin sees it.
#[derive(Debug, Serialize)]
pub struct Group {
    pub name: String,
    pub title: String,
    pub members: Vec<UserId>,
    /// The ids of the tiles of the build granted to the group.
    pub tiles: Vec<String>,
}

/// Every group with its members and tiles, by name. A grant kept for a
/// tile that has left the build is not reported.
pub async fn list_groups(
    pool: &PgPool,
    modules: &[skali_module_api::Module],
) -> Result<Vec<Group>, sqlx::Error> {
    let build: Vec<&str> = modules
        .iter()
        .flat_map(|module| &module.tiles)
        .map(|tile| tile.id.as_str())
        .collect();
    let rows = sqlx::query(
        "SELECT g.name, g.title,
                COALESCE(array_agg(m.user_id ORDER BY m.user_id)
                         FILTER (WHERE m.user_id IS NOT NULL), '{}') AS members,
                ARRAY(SELECT t.tile_id FROM skali.tile_grants t
                      WHERE t.group_id = g.id AND t.tile_id = ANY($1)
                      ORDER BY t.tile_id) AS tiles
         FROM skali.groups g
         LEFT JOIN skali.group_members m ON m.group_id = g.id
         GROUP BY g.id ORDER BY g.name",
    )
    .bind(&build)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .iter()
        .map(|row| Group {
            name: row.get("name"),
            title: row.get("title"),
            members: row.get("members"),
            tiles: row.get("tiles"),
        })
        .collect())
}

/// Creates a group; false when the name is taken.
pub async fn create_group(pool: &PgPool, name: &str, title: &str) -> Result<bool, sqlx::Error> {
    let done = sqlx::query(
        "INSERT INTO skali.groups (name, title) VALUES ($1, $2) ON CONFLICT (name) DO NOTHING",
    )
    .bind(name)
    .bind(title)
    .execute(pool)
    .await?;
    Ok(done.rows_affected() == 1)
}

/// What changing a group came to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GroupChange {
    Done,
    /// There is no such group (or user).
    NotFound,
    /// Another group already has the new name.
    NameTaken,
}

/// Gives a group a new name; its title stays.
pub async fn rename_group(
    pool: &PgPool,
    name: &str,
    new_name: &str,
) -> Result<GroupChange, sqlx::Error> {
    let done = sqlx::query("UPDATE skali.groups SET name = $2 WHERE name = $1")
        .bind(name)
        .bind(new_name)
        .execute(pool)
        .await;
    match done {
        Ok(done) if done.rows_affected() == 1 => Ok(GroupChange::Done),
        Ok(_) => Ok(GroupChange::NotFound),
        Err(sqlx::Error::Database(error)) if error.is_unique_violation() => {
            Ok(GroupChange::NameTaken)
        }
        Err(error) => Err(error),
    }
}

/// Removes a group and its memberships; false when there is no such group.
pub async fn remove_group(pool: &PgPool, name: &str) -> Result<bool, sqlx::Error> {
    let done = sqlx::query("DELETE FROM skali.groups WHERE name = $1")
        .bind(name)
        .execute(pool)
        .await?;
    Ok(done.rows_affected() == 1)
}

/// Puts a user in a group; already being a member is fine. NotFound when
/// the group or the user does not exist.
pub async fn add_member(
    pool: &PgPool,
    group: &str,
    user: UserId,
) -> Result<GroupChange, sqlx::Error> {
    let done = sqlx::query(
        "INSERT INTO skali.group_members (group_id, user_id)
         SELECT g.id, u.id FROM skali.groups g, skali.users u
         WHERE g.name = $1 AND u.id = $2 AND u.status <> 'deleted'
         FOR SHARE OF u
         ON CONFLICT DO NOTHING",
    )
    .bind(group)
    .bind(user)
    .execute(pool)
    .await?;
    if done.rows_affected() == 1 {
        return Ok(GroupChange::Done);
    }
    let known: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM skali.groups WHERE name = $1)
            AND EXISTS (SELECT 1 FROM skali.users WHERE id = $2 AND status <> 'deleted')",
    )
    .bind(group)
    .bind(user)
    .fetch_one(pool)
    .await?;
    Ok(if known {
        GroupChange::Done
    } else {
        GroupChange::NotFound
    })
}

/// Takes a user out of a group; not being a member is fine. NotFound
/// when the group does not exist.
pub async fn remove_member(
    pool: &PgPool,
    group: &str,
    user: UserId,
) -> Result<GroupChange, sqlx::Error> {
    let known: bool =
        sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM skali.groups WHERE name = $1)")
            .bind(group)
            .fetch_one(pool)
            .await?;
    if !known {
        return Ok(GroupChange::NotFound);
    }
    sqlx::query(
        "DELETE FROM skali.group_members
         WHERE user_id = $2 AND group_id = (SELECT id FROM skali.groups WHERE name = $1)",
    )
    .bind(group)
    .bind(user)
    .execute(pool)
    .await?;
    Ok(GroupChange::Done)
}

/// What is stored about one tile of the build.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TileSetting {
    pub enabled: bool,
    pub grants: Vec<super::access::Grant>,
}

/// Records every tile of the build that has no settings yet as turned
/// on. Tiles that left the build keep their settings.
pub async fn record_tiles_seen(
    pool: &PgPool,
    modules: &[skali_module_api::Module],
) -> Result<(), sqlx::Error> {
    for tile in modules.iter().flat_map(|module| &module.tiles) {
        sqlx::query("INSERT INTO skali.tile_settings (tile_id) VALUES ($1) ON CONFLICT DO NOTHING")
            .bind(&tile.id)
            .execute(pool)
            .await?;
    }
    Ok(())
}

/// The stored settings of every tile ever seen, by tile id.
pub async fn load_tile_settings(
    pool: &PgPool,
) -> Result<std::collections::HashMap<String, TileSetting>, sqlx::Error> {
    let rows = sqlx::query("SELECT tile_id, enabled FROM skali.tile_settings")
        .fetch_all(pool)
        .await?;
    let mut settings: std::collections::HashMap<String, TileSetting> = rows
        .iter()
        .map(|row| {
            (
                row.get("tile_id"),
                TileSetting {
                    enabled: row.get("enabled"),
                    grants: Vec::new(),
                },
            )
        })
        .collect();
    let grants = sqlx::query(
        "SELECT t.tile_id, t.grantee_kind, g.name AS group_name, t.user_id
         FROM skali.tile_grants t LEFT JOIN skali.groups g ON g.id = t.group_id
         ORDER BY t.id",
    )
    .fetch_all(pool)
    .await?;
    for row in &grants {
        let grant = match row.get::<String, _>("grantee_kind").as_str() {
            "public" => super::access::Grant::Public,
            "group" => super::access::Grant::Group(row.get("group_name")),
            "user" => super::access::Grant::User(row.get("user_id")),
            _ => super::access::Grant::LoggedIn,
        };
        if let Some(setting) = settings.get_mut(row.get::<&str, _>("tile_id")) {
            setting.grants.push(grant);
        }
    }
    Ok(settings)
}

/// Turns a tile on or off; false when the tile has no settings.
pub async fn set_tile_enabled(
    pool: &PgPool,
    tile: &str,
    enabled: bool,
) -> Result<bool, sqlx::Error> {
    let done = sqlx::query("UPDATE skali.tile_settings SET enabled = $2 WHERE tile_id = $1")
        .bind(tile)
        .bind(enabled)
        .execute(pool)
        .await?;
    Ok(done.rows_affected() == 1)
}

/// Gives `grant` on a tile; false when the tile has no settings or the
/// group or user does not exist. A deleted account does not exist.
pub async fn add_grant(
    pool: &PgPool,
    tile: &str,
    grant: &super::access::Grant,
) -> Result<bool, sqlx::Error> {
    let known = sqlx::query("SELECT 1 FROM skali.tile_settings WHERE tile_id = $1")
        .bind(tile)
        .fetch_optional(pool)
        .await?
        .is_some();
    if !known {
        return Ok(false);
    }
    match grant {
        super::access::Grant::Group(name) => {
            sqlx::query(
                "INSERT INTO skali.tile_grants (tile_id, grantee_kind, group_id)
                 SELECT $1, 'group', id FROM skali.groups WHERE name = $2
                 ON CONFLICT DO NOTHING",
            )
            .bind(tile)
            .bind(name)
            .execute(pool)
            .await?;
            let group_exists =
                sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM skali.groups WHERE name = $1)")
                    .bind(name)
                    .fetch_one(pool)
                    .await?;
            Ok(group_exists)
        }
        super::access::Grant::User(user) => {
            sqlx::query(
                "INSERT INTO skali.tile_grants (tile_id, grantee_kind, user_id)
                 SELECT $1, 'user', id FROM skali.users WHERE id = $2 AND status <> 'deleted'
                 FOR SHARE
                 ON CONFLICT DO NOTHING",
            )
            .bind(tile)
            .bind(user)
            .execute(pool)
            .await?;
            let user_exists = sqlx::query_scalar(
                "SELECT EXISTS (SELECT 1 FROM skali.users WHERE id = $1 AND status <> 'deleted')",
            )
            .bind(user)
            .fetch_one(pool)
            .await?;
            Ok(user_exists)
        }
        flat => {
            sqlx::query(
                "INSERT INTO skali.tile_grants (tile_id, grantee_kind) VALUES ($1, $2)
                 ON CONFLICT DO NOTHING",
            )
            .bind(tile)
            .bind(match flat {
                super::access::Grant::Public => "public",
                _ => "logged_in",
            })
            .execute(pool)
            .await?;
            Ok(true)
        }
    }
}

/// Takes `grant` away from a tile; false when the tile did not have it.
pub async fn remove_grant(
    pool: &PgPool,
    tile: &str,
    grant: &super::access::Grant,
) -> Result<bool, sqlx::Error> {
    let done = match grant {
        super::access::Grant::Group(name) => {
            sqlx::query(
                "DELETE FROM skali.tile_grants WHERE tile_id = $1
                 AND group_id = (SELECT id FROM skali.groups WHERE name = $2)",
            )
            .bind(tile)
            .bind(name)
            .execute(pool)
            .await?
        }
        super::access::Grant::User(user) => {
            sqlx::query("DELETE FROM skali.tile_grants WHERE tile_id = $1 AND user_id = $2")
                .bind(tile)
                .bind(user)
                .execute(pool)
                .await?
        }
        flat => {
            sqlx::query(
                "DELETE FROM skali.tile_grants
                 WHERE tile_id = $1 AND grantee_kind = $2 AND group_id IS NULL",
            )
            .bind(tile)
            .bind(match flat {
                super::access::Grant::Public => "public",
                _ => "logged_in",
            })
            .execute(pool)
            .await?
        }
    };
    Ok(done.rows_affected() == 1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testdb::TestDb;
    use skali_module_api::{Module, Tile};

    async fn migrated() -> (TestDb, PgPool) {
        let db = TestDb::new().await;
        crate::database::migrate_command(Some(&db.url()), &[])
            .await
            .unwrap();
        let pool = db.pool().await;
        (db, pool)
    }

    fn build(tiles: &[&str]) -> Vec<Module> {
        vec![tiles.iter().fold(Module::new("club"), |module, id| {
            module.tile(Tile::new(*id))
        })]
    }

    #[tokio::test]
    async fn a_new_tile_is_recorded_as_turned_on_and_a_tile_that_leaves_keeps_its_settings() {
        let (_db, pool) = migrated().await;
        record_tiles_seen(&pool, &build(&["board", "news"]))
            .await
            .unwrap();
        record_tiles_seen(&pool, &build(&["news"])).await.unwrap();
        let settings = load_tile_settings(&pool).await.unwrap();
        let mut seen: Vec<(&str, bool)> = settings
            .iter()
            .map(|(id, setting)| (id.as_str(), setting.enabled))
            .collect();
        seen.sort();
        assert_eq!(seen, [("board", true), ("news", true)]);
    }
}
