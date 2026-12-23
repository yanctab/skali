//! The accounts in the database.

use chrono::{DateTime, Utc};
use serde::Serialize;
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
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Erasure {
    Done,
    /// There is no such account, or it is already deleted.
    NotFound,
    /// The account is the only active admin; nothing was changed.
    LastAdmin,
    /// The account is the actor's own; nothing was changed.
    OwnAccount,
}

/// Deletes an account as ADR 0016 says: the row stays, without personal
/// data, and everything else that is about the person goes. Every table
/// that holds user data is handled here, inside the caller's transaction.
pub async fn erase_account(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    actor: UserId,
    user: UserId,
) -> Result<Erasure, sqlx::Error> {
    if actor == user {
        return Ok(Erasure::OwnAccount);
    }
    let last_admin = is_last_admin(tx, user).await?;
    // Locking the row makes a second deletion, and every write that
    // checks the status, wait for this one.
    let email: Option<String> = sqlx::query_scalar(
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
    super::throttle::forget_account(&mut **tx, &email).await?;
    super::audit::erase_user(tx, user, &email).await?;
    Ok(Erasure::Done)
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
         SELECT id, $2 FROM skali.users WHERE id = $1 AND status <> 'deleted' FOR SHARE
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
    pub email: String,
    pub display_name: String,
    pub is_admin: bool,
    pub status: String,
    pub groups: Vec<String>,
    pub scoped_roles: Vec<super::ScopedRole>,
    pub last_login_at: Option<DateTime<Utc>>,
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
         RETURNING id, email, display_name, is_admin, status, last_login_at",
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
        "SELECT id, email, display_name, is_admin, status, last_login_at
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
    /// An admin's override of the tile's declared visibility.
    pub visibility: Option<skali_module_api::Visibility>,
    /// The tile's order within its section; lowest first.
    pub position: Option<i32>,
    /// The section an admin put the tile in.
    pub section: Option<i64>,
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
    let rows = sqlx::query(
        "SELECT tile_id, enabled, visibility, position, section_id FROM skali.tile_settings",
    )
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
                    visibility: row.get::<Option<String>, _>("visibility").map(|name| {
                        match name.as_str() {
                            "hidden" => skali_module_api::Visibility::Hidden,
                            _ => skali_module_api::Visibility::Locked,
                        }
                    }),
                    position: row.get("position"),
                    section: row.get("section_id"),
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

/// One change to the settings of a tile.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TileChange {
    Enabled(bool),
    Visibility(skali_module_api::Visibility),
    Position(i32),
    Section(Option<i64>),
}

/// Applies `change` to a tile; false when the tile has no settings or
/// the section does not exist.
pub async fn change_tile(
    pool: &PgPool,
    tile: &str,
    change: TileChange,
) -> Result<bool, sqlx::Error> {
    let query = match change {
        TileChange::Enabled(enabled) => {
            sqlx::query("UPDATE skali.tile_settings SET enabled = $2 WHERE tile_id = $1")
                .bind(tile)
                .bind(enabled)
        }
        TileChange::Visibility(visibility) => {
            sqlx::query("UPDATE skali.tile_settings SET visibility = $2 WHERE tile_id = $1")
                .bind(tile)
                .bind(match visibility {
                    skali_module_api::Visibility::Hidden => "hidden",
                    skali_module_api::Visibility::Locked => "locked",
                })
        }
        TileChange::Position(position) => {
            sqlx::query("UPDATE skali.tile_settings SET position = $2 WHERE tile_id = $1")
                .bind(tile)
                .bind(position)
        }
        // A position is one within a section, so a new section clears it.
        TileChange::Section(section) => sqlx::query(
            "UPDATE skali.tile_settings SET section_id = $2,
                 position = CASE WHEN section_id IS NOT DISTINCT FROM $2
                     THEN position END
             WHERE tile_id = $1
             AND ($2 IS NULL OR EXISTS (SELECT 1 FROM skali.sections WHERE id = $2))",
        )
        .bind(tile)
        .bind(section),
    };
    Ok(query.execute(pool).await?.rows_affected() == 1)
}

/// When no tile of `build` in the section of `tile` has a position,
/// gives each of them its place in build order, counted from 0.
pub async fn fill_positions(pool: &PgPool, build: &[&str], tile: &str) -> Result<(), sqlx::Error> {
    sqlx::query(
        "WITH members AS (
             SELECT s.tile_id, s.position, row_number() OVER (ORDER BY b.ord) - 1 AS place
             FROM unnest($1::text[]) WITH ORDINALITY AS b (tile_id, ord)
             JOIN skali.tile_settings s ON s.tile_id = b.tile_id
             WHERE s.section_id IS NOT DISTINCT FROM
                 (SELECT section_id FROM skali.tile_settings WHERE tile_id = $2)
         )
         UPDATE skali.tile_settings s SET position = m.place::integer
         FROM members m
         WHERE s.tile_id = m.tile_id
             AND NOT EXISTS (SELECT 1 FROM members WHERE position IS NOT NULL)",
    )
    .bind(build)
    .bind(tile)
    .execute(pool)
    .await?;
    Ok(())
}

/// A heading on the panel that tiles are grouped under.
#[derive(Debug, Serialize)]
pub struct Section {
    pub id: i64,
    pub title: String,
    pub position: i32,
}

/// The panel's own texts, `None` when unset, and whether the welcome
/// section is shown.
#[derive(Debug, Serialize)]
pub struct PanelTexts {
    pub name: Option<String>,
    pub label: Option<String>,
    pub heading: Option<String>,
    pub description: Option<String>,
    pub show_welcome: bool,
}

/// One of the panel's texts.
#[derive(Debug, Clone, Copy, clap::ValueEnum)]
pub enum PanelText {
    Name,
    Label,
    Heading,
    Description,
}

pub async fn load_panel_texts(pool: &PgPool) -> Result<PanelTexts, sqlx::Error> {
    let row =
        sqlx::query("SELECT name, label, heading, description, show_welcome FROM skali.panel")
            .fetch_one(pool)
            .await?;
    Ok(PanelTexts {
        name: row.get("name"),
        label: row.get("label"),
        heading: row.get("heading"),
        description: row.get("description"),
        show_welcome: row.get("show_welcome"),
    })
}

/// Stores one of the panel's texts; false when it already was that.
pub async fn set_panel_text(
    pool: &PgPool,
    text: PanelText,
    value: Option<&str>,
) -> Result<bool, sqlx::Error> {
    let statement = match text {
        PanelText::Name => "UPDATE skali.panel SET name = $1 WHERE name IS DISTINCT FROM $1",
        PanelText::Label => "UPDATE skali.panel SET label = $1 WHERE label IS DISTINCT FROM $1",
        PanelText::Heading => {
            "UPDATE skali.panel SET heading = $1 WHERE heading IS DISTINCT FROM $1"
        }
        PanelText::Description => {
            "UPDATE skali.panel SET description = $1 WHERE description IS DISTINCT FROM $1"
        }
    };
    let done = sqlx::query(statement).bind(value).execute(pool).await?;
    Ok(done.rows_affected() > 0)
}

/// Turns the welcome section on or off; false when it already was.
pub async fn set_welcome_shown(pool: &PgPool, shown: bool) -> Result<bool, sqlx::Error> {
    let done = sqlx::query("UPDATE skali.panel SET show_welcome = $1 WHERE show_welcome <> $1")
        .bind(shown)
        .execute(pool)
        .await?;
    Ok(done.rows_affected() > 0)
}

/// Every section, in panel order.
pub async fn list_sections(pool: &PgPool) -> Result<Vec<Section>, sqlx::Error> {
    let rows = sqlx::query("SELECT id, title, position FROM skali.sections ORDER BY position, id")
        .fetch_all(pool)
        .await?;
    Ok(rows
        .iter()
        .map(|row| Section {
            id: row.get("id"),
            title: row.get("title"),
            position: row.get("position"),
        })
        .collect())
}

/// Adds a section after the last one.
pub async fn create_section(pool: &PgPool, title: &str) -> Result<Section, sqlx::Error> {
    let row = sqlx::query(
        "INSERT INTO skali.sections (title, position)
         SELECT $1, COALESCE(MAX(position) + 1, 0) FROM skali.sections
         RETURNING id, position",
    )
    .bind(title)
    .fetch_one(pool)
    .await?;
    Ok(Section {
        id: row.get("id"),
        title: title.to_string(),
        position: row.get("position"),
    })
}

/// False when there is no such section.
pub async fn rename_section(pool: &PgPool, id: i64, title: &str) -> Result<bool, sqlx::Error> {
    let done = sqlx::query("UPDATE skali.sections SET title = $2 WHERE id = $1")
        .bind(id)
        .bind(title)
        .execute(pool)
        .await?;
    Ok(done.rows_affected() == 1)
}

/// False when there is no such section.
pub async fn position_section(pool: &PgPool, id: i64, position: i32) -> Result<bool, sqlx::Error> {
    let done = sqlx::query("UPDATE skali.sections SET position = $2 WHERE id = $1")
        .bind(id)
        .bind(position)
        .execute(pool)
        .await?;
    Ok(done.rows_affected() == 1)
}

/// Deletes a section, leaving its tiles with none and no position;
/// false when there is no such section.
pub async fn remove_section(pool: &PgPool, id: i64) -> Result<bool, sqlx::Error> {
    let mut tx = pool.begin().await?;
    sqlx::query("UPDATE skali.tile_settings SET position = NULL WHERE section_id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    let done = sqlx::query("DELETE FROM skali.sections WHERE id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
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
        let pool = crate::database::pool(Some(&db.url())).await.unwrap();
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
