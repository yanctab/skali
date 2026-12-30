//! `skali admin create`: the way the first admin comes to exist.

use crate::language::Language;
use crate::PanelLayout;
use std::net::IpAddr;

use chrono::{DateTime, Utc};
use sqlx::PgPool;

use super::access::{tile_reasons, Grant, Reason};
use super::audit::{self, Actor};
use super::links::{self, Purpose};
use super::sessions;
use super::store;

/// Creates (or reuses) the admin account for `email` and returns its
/// one-time setup link. No password exists until the link is redeemed.
pub async fn create(
    pool: &PgPool,
    email: &str,
    name: Option<&str>,
    public_url: &str,
    now: DateTime<Utc>,
) -> Result<String, sqlx::Error> {
    let user = store::create_or_get_user(pool, email, name).await?;
    store::set_admin(pool, user).await?;
    let secret = links::issue(pool, Purpose::Setup, user, None, now).await?;
    Ok(format!(
        "{}/setup#{secret}",
        public_url.trim_end_matches('/')
    ))
}

/// What `invite` hands back: the new account and its one-time link.
pub struct Invitation {
    pub user: store::UserSummary,
    pub link: String,
}

/// `email` is already an account.
#[derive(Debug)]
pub enum InviteError {
    EmailTaken,
    Database(sqlx::Error),
}

impl From<sqlx::Error> for InviteError {
    fn from(error: sqlx::Error) -> Self {
        InviteError::Database(error)
    }
}

/// An admin adds a user: the account is `invited` and the one-time link
/// to set a password is returned once. Both steps are audited, without
/// the link's secret.
pub async fn invite(
    pool: &PgPool,
    actor: store::UserId,
    email: &str,
    name: Option<&str>,
    public_url: &str,
    ip: Option<IpAddr>,
    now: DateTime<Utc>,
) -> Result<Invitation, InviteError> {
    let user = store::invite_user(pool, email, name, actor)
        .await?
        .ok_or(InviteError::EmailTaken)?;
    let id = user.id.to_string();
    audit::record(
        pool,
        Actor::User(actor),
        "user.created",
        Some(("user", &id)),
        serde_json::json!({ "email": user.email, "display_name": user.display_name }),
        ip,
    )
    .await?;
    let link = invitation_link(pool, actor, user.id, public_url, ip, now).await?;
    Ok(Invitation { user, link })
}

/// Why no user was registered.
#[derive(Debug)]
pub enum RegisterError {
    /// The name is blank.
    NameRequired,
    Database(sqlx::Error),
}

impl From<sqlx::Error> for RegisterError {
    fn from(error: sqlx::Error) -> Self {
        RegisterError::Database(error)
    }
}

/// An admin registers a user with a name and no address (ADR 0037).
/// Audited.
pub async fn register(
    pool: &PgPool,
    actor: store::UserId,
    name: &str,
    ip: Option<IpAddr>,
) -> Result<store::UserSummary, RegisterError> {
    let name = name.trim();
    if name.is_empty() {
        return Err(RegisterError::NameRequired);
    }
    let user = store::register_user(pool, name, actor).await?;
    audit::record(
        pool,
        Actor::User(actor),
        "user.created",
        Some(("user", &user.id.to_string())),
        serde_json::json!({ "display_name": user.display_name }),
        ip,
    )
    .await?;
    Ok(user)
}

/// Why an address was not added, corrected or taken away.
#[derive(Debug)]
pub enum AddressError {
    /// The address is not well formed.
    Invalid,
    Store(store::AddressError),
}

impl From<store::AddressError> for AddressError {
    fn from(error: store::AddressError) -> Self {
        AddressError::Store(error)
    }
}

impl From<sqlx::Error> for AddressError {
    fn from(error: sqlx::Error) -> Self {
        AddressError::Store(error.into())
    }
}

/// An admin adds an address to a registered user, or corrects that of an
/// invited one (ADR 0037 §2). The account is `invited` and its link to set a
/// password is returned once. Audited, without the address.
pub async fn set_address(
    pool: &PgPool,
    actor: store::UserId,
    user: store::UserId,
    email: &str,
    public_url: &str,
    ip: Option<IpAddr>,
    now: DateTime<Utc>,
) -> Result<Invitation, AddressError> {
    let email = store::normalise_email(email);
    if !skali_module_api::well_formed_address(&email) {
        return Err(AddressError::Invalid);
    }
    let change = store::set_address(pool, actor, user, Some(&email)).await?;
    address_audit(pool, actor, user, change, ip).await?;
    let link = invitation_link(pool, actor, user, public_url, ip, now).await?;
    let user = store::summary(pool, user)
        .await?
        .ok_or(store::AddressError::NotFound)?;
    Ok(Invitation { user, link })
}

/// An admin takes the address from an invited user, who is then registered
/// again. Audited.
pub async fn remove_address(
    pool: &PgPool,
    actor: store::UserId,
    user: store::UserId,
    ip: Option<IpAddr>,
) -> Result<(), AddressError> {
    let change = store::set_address(pool, actor, user, None).await?;
    address_audit(pool, actor, user, change, ip).await?;
    Ok(())
}

async fn address_audit(
    pool: &PgPool,
    actor: store::UserId,
    user: store::UserId,
    change: store::AddressChange,
    ip: Option<IpAddr>,
) -> Result<(), sqlx::Error> {
    let action = match change {
        store::AddressChange::Added => "user.address_added",
        store::AddressChange::Changed => "user.address_changed",
        store::AddressChange::Removed => "user.address_removed",
    };
    audit::record(
        pool,
        Actor::User(actor),
        action,
        Some(("user", &user.to_string())),
        serde_json::json!({}),
        ip,
    )
    .await
}

/// Issues the invitation link of a user and returns it. Audited, without
/// the link's secret.
async fn invitation_link(
    pool: &PgPool,
    actor: store::UserId,
    user: store::UserId,
    public_url: &str,
    ip: Option<IpAddr>,
    now: DateTime<Utc>,
) -> Result<String, sqlx::Error> {
    let secret = links::issue(pool, Purpose::Invitation, user, Some(actor), now).await?;
    audit::record(
        pool,
        Actor::User(actor),
        "link.issued",
        Some(("user", &user.to_string())),
        serde_json::json!({
            "purpose": "invitation",
            "expires_at": now + Purpose::Invitation.lifetime(),
        }),
        ip,
    )
    .await?;
    Ok(format!(
        "{}/setup#{secret}",
        public_url.trim_end_matches('/')
    ))
}

/// What asking for a password link came to.
#[derive(Debug, PartialEq, Eq)]
pub enum PasswordLink {
    Issued(String),
    /// There is no such user.
    NotFound,
    /// The user has no address, and so no password (ADR 0037).
    Registered,
}

/// An admin makes a one-time link for a user to set a new password; the
/// link is returned once. The step is audited, without the link's
/// secret.
pub async fn password_link(
    pool: &PgPool,
    actor: store::UserId,
    user: store::UserId,
    public_url: &str,
    ip: Option<IpAddr>,
    now: DateTime<Utc>,
) -> Result<PasswordLink, sqlx::Error> {
    match store::status_of(pool, user).await?.as_deref() {
        None => return Ok(PasswordLink::NotFound),
        Some("registered") => return Ok(PasswordLink::Registered),
        Some(_) => {}
    }
    let secret = links::issue(pool, Purpose::Password, user, Some(actor), now).await?;
    audit::record(
        pool,
        Actor::User(actor),
        "link.issued",
        Some(("user", &user.to_string())),
        serde_json::json!({
            "purpose": "password",
            "expires_at": now + Purpose::Password.lifetime(),
        }),
        ip,
    )
    .await?;
    Ok(PasswordLink::Issued(format!(
        "{}/setup#{secret}",
        public_url.trim_end_matches('/')
    )))
}

/// An admin disables or re-enables an account. Disabling ends every
/// session of the user at once. The step is audited. False when there
/// is no such user, and the only active admin cannot be disabled.
pub async fn set_status(
    pool: &PgPool,
    actor: store::UserId,
    user: store::UserId,
    status: store::Status,
    ip: Option<IpAddr>,
    now: DateTime<Utc>,
) -> Result<store::Change, sqlx::Error> {
    let change = store::set_status(pool, user, status).await?;
    if change != store::Change::Done {
        return Ok(change);
    }
    if status == store::Status::Disabled {
        sessions::end_all(pool, user, now).await?;
    }
    let action = match status {
        store::Status::Active => "user.enabled",
        store::Status::Disabled => "user.disabled",
    };
    audit::record(
        pool,
        Actor::User(actor),
        action,
        Some(("user", &user.to_string())),
        serde_json::json!({}),
        ip,
    )
    .await?;
    Ok(store::Change::Done)
}

/// An admin makes a user an admin, or takes it back. The step is
/// audited. The only active admin cannot lose the flag.
pub async fn set_admin(
    pool: &PgPool,
    actor: store::UserId,
    user: store::UserId,
    is_admin: bool,
    ip: Option<IpAddr>,
) -> Result<store::Change, sqlx::Error> {
    let change = store::set_admin_flag(pool, user, is_admin).await?;
    if change != store::Change::Done {
        return Ok(change);
    }
    let action = if is_admin {
        "user.admin_granted"
    } else {
        "user.admin_revoked"
    };
    audit::record(
        pool,
        Actor::User(actor),
        action,
        Some(("user", &user.to_string())),
        serde_json::json!({}),
        ip,
    )
    .await?;
    Ok(store::Change::Done)
}

/// An admin deletes an account: it is anonymised for good (ADR 0016).
/// The erasure and its audit entry are one transaction. The only active
/// admin cannot be deleted, and no admin their own account.
pub async fn delete_user(
    pool: &PgPool,
    modules: &[skali_module_api::Module],
    actor: store::UserId,
    user: store::UserId,
    ip: Option<IpAddr>,
) -> Result<store::Erasure, sqlx::Error> {
    let mut tx = pool.begin().await?;
    let erasure = store::erase_account(&mut tx, modules, actor, user).await?;
    if erasure != store::Erasure::Done {
        return Ok(erasure);
    }
    audit::record(
        &mut *tx,
        Actor::User(actor),
        "user.deleted",
        Some(("user", &user.to_string())),
        serde_json::json!({}),
        ip,
    )
    .await?;
    tx.commit().await?;
    Ok(erasure)
}

/// An admin ends every session of a user; the account stays active.
/// The step is audited. False when there is no such user.
pub async fn logout_everywhere(
    pool: &PgPool,
    actor: store::UserId,
    user: store::UserId,
    ip: Option<IpAddr>,
    now: DateTime<Utc>,
) -> Result<bool, sqlx::Error> {
    if !store::user_exists(pool, user).await? {
        return Ok(false);
    }
    sessions::end_all(pool, user, now).await?;
    audit::record(
        pool,
        Actor::User(actor),
        "user.logged_out_everywhere",
        Some(("user", &user.to_string())),
        serde_json::json!({}),
        ip,
    )
    .await?;
    Ok(true)
}

/// Why a group action was refused.
#[derive(Debug, PartialEq, Eq)]
pub enum GroupError {
    /// The name is not a lowercase slug.
    InvalidName,
    /// The name is kept for the admin role.
    Reserved,
    /// Another group has the name.
    NameTaken,
    /// There is no such group.
    NotFound,
    Database(String),
}

impl From<sqlx::Error> for GroupError {
    fn from(error: sqlx::Error) -> Self {
        GroupError::Database(error.to_string())
    }
}

/// A lowercase slug: letters and digits, with single hyphens between.
fn check_group_name(name: &str) -> Result<(), GroupError> {
    if name == "admin" {
        return Err(GroupError::Reserved);
    }
    let slug = !name.is_empty()
        && name.split('-').all(|part| {
            !part.is_empty()
                && part
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        });
    if slug {
        Ok(())
    } else {
        Err(GroupError::InvalidName)
    }
}

/// An admin creates a group; the title defaults to the name. Audited.
pub async fn create_group(
    pool: &PgPool,
    actor: store::UserId,
    name: &str,
    title: Option<&str>,
    ip: Option<IpAddr>,
) -> Result<(), GroupError> {
    check_group_name(name)?;
    let title = title.unwrap_or(name);
    if !store::create_group(pool, name, title).await? {
        return Err(GroupError::NameTaken);
    }
    audit::record(
        pool,
        Actor::User(actor),
        "group.created",
        Some(("group", name)),
        serde_json::json!({ "title": title }),
        ip,
    )
    .await?;
    Ok(())
}

/// An admin gives a group a new name. Audited.
pub async fn rename_group(
    pool: &PgPool,
    actor: store::UserId,
    name: &str,
    new_name: &str,
    ip: Option<IpAddr>,
) -> Result<(), GroupError> {
    check_group_name(new_name)?;
    match store::rename_group(pool, name, new_name).await? {
        store::GroupChange::Done => {}
        store::GroupChange::NotFound => return Err(GroupError::NotFound),
        store::GroupChange::NameTaken => return Err(GroupError::NameTaken),
    }
    audit::record(
        pool,
        Actor::User(actor),
        "group.renamed",
        Some(("group", new_name)),
        serde_json::json!({ "from": name }),
        ip,
    )
    .await?;
    Ok(())
}

/// An admin removes a group and its memberships. Audited.
pub async fn remove_group(
    pool: &PgPool,
    actor: store::UserId,
    name: &str,
    ip: Option<IpAddr>,
) -> Result<(), GroupError> {
    if !store::remove_group(pool, name).await? {
        return Err(GroupError::NotFound);
    }
    audit::record(
        pool,
        Actor::User(actor),
        "group.removed",
        Some(("group", name)),
        serde_json::json!({}),
        ip,
    )
    .await?;
    Ok(())
}

/// An admin puts a user in a group. Audited.
pub async fn add_member(
    pool: &PgPool,
    actor: store::UserId,
    group: &str,
    user: store::UserId,
    ip: Option<IpAddr>,
) -> Result<(), GroupError> {
    if store::add_member(pool, group, user).await? != store::GroupChange::Done {
        return Err(GroupError::NotFound);
    }
    audit::record(
        pool,
        Actor::User(actor),
        "group.member_added",
        Some(("group", group)),
        serde_json::json!({ "user_id": user }),
        ip,
    )
    .await?;
    Ok(())
}

/// An admin takes a user out of a group. Audited.
pub async fn remove_member(
    pool: &PgPool,
    actor: store::UserId,
    group: &str,
    user: store::UserId,
    ip: Option<IpAddr>,
) -> Result<(), GroupError> {
    if store::remove_member(pool, group, user).await? != store::GroupChange::Done {
        return Err(GroupError::NotFound);
    }
    audit::record(
        pool,
        Actor::User(actor),
        "group.member_removed",
        Some(("group", group)),
        serde_json::json!({ "user_id": user }),
        ip,
    )
    .await?;
    Ok(())
}

/// The scope types and role names one module of the build declares.
#[derive(Debug, serde::Serialize)]
pub struct ModuleRoles {
    pub module: String,
    pub scope_types: Vec<skali_module_api::ScopeType>,
    pub roles: Vec<String>,
}

/// What the modules of the build declare that a scoped role can be
/// given on; modules that declare neither are left out.
pub fn declared_roles(modules: &[skali_module_api::Module]) -> Vec<ModuleRoles> {
    modules
        .iter()
        .filter(|m| !m.scope_types.is_empty() || !m.roles().is_empty())
        .map(|m| ModuleRoles {
            module: m.id.clone(),
            scope_types: m.scope_types.clone(),
            roles: m.roles().into_iter().map(String::from).collect(),
        })
        .collect()
}

/// Why a scoped role could not be changed.
#[derive(Debug)]
pub enum ScopedRoleError {
    /// There is no such user.
    NotFound,
    /// No module of the build declares the role.
    UnknownRole,
    /// No module of the build declares the scope type.
    UnknownScopeType,
    Database(sqlx::Error),
}

impl From<sqlx::Error> for ScopedRoleError {
    fn from(error: sqlx::Error) -> Self {
        ScopedRoleError::Database(error)
    }
}

/// An admin gives a user a scoped role. Audited.
pub async fn assign_scoped_role(
    pool: &PgPool,
    modules: &[skali_module_api::Module],
    actor: store::UserId,
    user: store::UserId,
    role: &super::ScopedRole,
    ip: Option<IpAddr>,
) -> Result<(), ScopedRoleError> {
    if !modules
        .iter()
        .any(|m| m.roles().contains(&role.role.as_str()))
    {
        return Err(ScopedRoleError::UnknownRole);
    }
    if !modules
        .iter()
        .any(|m| m.scope_types.iter().any(|t| t.id == role.scope_type))
    {
        return Err(ScopedRoleError::UnknownScopeType);
    }
    if store::assign_scoped_role(pool, user, role).await? != store::Change::Done {
        return Err(ScopedRoleError::NotFound);
    }
    audit::record(
        pool,
        Actor::User(actor),
        "scoped_role.assigned",
        Some(("user", &user.to_string())),
        serde_json::json!({
            "role": role.role,
            "scope_type": role.scope_type,
            "scope_id": role.scope_id,
        }),
        ip,
    )
    .await?;
    Ok(())
}

/// An admin takes a scoped role from a user. Audited.
pub async fn remove_scoped_role(
    pool: &PgPool,
    actor: store::UserId,
    user: store::UserId,
    role: &super::ScopedRole,
    ip: Option<IpAddr>,
) -> Result<(), ScopedRoleError> {
    if store::remove_scoped_role(pool, user, role).await? != store::Change::Done {
        return Err(ScopedRoleError::NotFound);
    }
    audit::record(
        pool,
        Actor::User(actor),
        "scoped_role.removed",
        Some(("user", &user.to_string())),
        serde_json::json!({
            "role": role.role,
            "scope_type": role.scope_type,
            "scope_id": role.scope_id,
        }),
        ip,
    )
    .await?;
    Ok(())
}

/// Creates the admin for `email` when no admin exists yet, through the
/// same path as `skali admin create`; returns its setup link, or `None`
/// when an admin already exists. Audited as done by the system.
pub async fn bootstrap(
    pool: &PgPool,
    email: &str,
    public_url: &str,
    now: DateTime<Utc>,
) -> Result<Option<String>, sqlx::Error> {
    if store::any_admin(pool).await? {
        return Ok(None);
    }
    let link = create(pool, email, None, public_url, now).await?;
    audit::record(
        pool,
        Actor::System,
        "admin.bootstrapped",
        Some(("user", &store::normalise_email(email))),
        serde_json::json!({}),
        None,
    )
    .await?;
    Ok(Some(link))
}

/// Why a tile grant could not be changed.
#[derive(Debug)]
pub enum TileGrantError {
    /// The build has no such tile, or it has no such grant.
    NotFound,
    /// Only a tile whose rule is Public may be granted to the public.
    TileNotPublic,
    Database(sqlx::Error),
}

impl From<sqlx::Error> for TileGrantError {
    fn from(error: sqlx::Error) -> Self {
        TileGrantError::Database(error)
    }
}

/// The availability rule of a tile of the build; `None` when the build
/// has no such tile, `Some(None)` when the tile names no known rule.
fn tile_rule<'a>(
    modules: &'a [skali_module_api::Module],
    tile: &str,
) -> Option<Option<&'a skali_module_api::Rule>> {
    modules.iter().find_map(|module| {
        let found = module.tiles.iter().find(|t| t.id == tile)?;
        Some(
            found
                .available_with
                .as_deref()
                .and_then(|name| module.rule_for(name)),
        )
    })
}

/// An admin grants a tile to all logged-in users or to the public. The
/// public may only be granted a tile whose rule is Public. Audited.
pub async fn grant_tile(
    pool: &PgPool,
    modules: &[skali_module_api::Module],
    actor: store::UserId,
    tile: &str,
    grant: &Grant,
    ip: Option<IpAddr>,
) -> Result<(), TileGrantError> {
    let rule = tile_rule(modules, tile).ok_or(TileGrantError::NotFound)?;
    if *grant == Grant::Public && !matches!(rule, Some(skali_module_api::Rule::Public)) {
        return Err(TileGrantError::TileNotPublic);
    }
    if !store::add_grant(pool, tile, grant).await? {
        return Err(TileGrantError::NotFound);
    }
    audit::record(
        pool,
        Actor::User(actor),
        "tile.granted",
        Some(("tile", tile)),
        serde_json::json!({ "grant": grant }),
        ip,
    )
    .await?;
    Ok(())
}

/// An admin takes a grant away from a tile. Audited.
pub async fn revoke_tile(
    pool: &PgPool,
    actor: store::UserId,
    tile: &str,
    grant: &Grant,
    ip: Option<IpAddr>,
) -> Result<(), TileGrantError> {
    if !store::remove_grant(pool, tile, grant).await? {
        return Err(TileGrantError::NotFound);
    }
    audit::record(
        pool,
        Actor::User(actor),
        "tile.revoked",
        Some(("tile", tile)),
        serde_json::json!({ "grant": grant }),
        ip,
    )
    .await?;
    Ok(())
}

/// An admin turns a tile on or off. Audited.
pub async fn change_tile(
    pool: &PgPool,
    modules: &[skali_module_api::Module],
    actor: store::UserId,
    tile: &str,
    enabled: bool,
    ip: Option<IpAddr>,
) -> Result<(), TileGrantError> {
    tile_rule(modules, tile).ok_or(TileGrantError::NotFound)?;
    if !store::set_tile_enabled(pool, tile, enabled).await? {
        return Err(TileGrantError::NotFound);
    }
    let action = if enabled {
        "tile.enabled"
    } else {
        "tile.disabled"
    };
    audit::record(
        pool,
        Actor::User(actor),
        action,
        Some(("tile", tile)),
        serde_json::json!({}),
        ip,
    )
    .await?;
    Ok(())
}

/// A tile as the admin sees it.
#[derive(Debug, serde::Serialize)]
pub struct TileEntry {
    pub id: String,
    pub module: String,
    pub title: String,
    /// The rule the tile's code declares for its availability.
    pub rule: Option<skali_module_api::Rule>,
    pub enabled: bool,
    pub grants: Vec<Grant>,
    /// The permission that makes the tile available.
    pub permission: Option<String>,
    /// False when the panel config does not list the tile: the panel has no
    /// card for it, but access to it counts all the same.
    pub on_panel: bool,
}

/// Every tile of the build with its declared rule, settings and grants, with
/// its title in `language`, or the plain one when none is asked for.
pub async fn list_tiles(
    pool: &PgPool,
    modules: &[skali_module_api::Module],
    layout: &PanelLayout,
    language: Option<Language>,
) -> Result<Vec<TileEntry>, sqlx::Error> {
    let settings = store::load_tile_settings(pool).await?;
    Ok(modules
        .iter()
        .flat_map(|module| module.tiles.iter().map(move |tile| (module, tile)))
        .map(|(module, tile)| {
            let setting = settings.get(&tile.id);
            TileEntry {
                id: tile.id.clone(),
                module: module.id.clone(),
                title: language
                    .map_or(tile.title.as_str(), |language| {
                        tile.title_for(language.code())
                    })
                    .to_string(),
                rule: tile
                    .available_with
                    .as_deref()
                    .and_then(|name| module.rule_for(name))
                    .cloned(),
                enabled: setting.is_none_or(|s| s.enabled),
                grants: setting.map(|s| s.grants.clone()).unwrap_or_default(),
                permission: tile.available_with.clone(),
                on_panel: layout.lists(&tile.id),
            }
        })
        .collect())
}

/// The tiles the grants give one user.
#[derive(Debug, serde::Serialize)]
pub struct UserTiles {
    /// An admin may use every tile that is switched on, with or without one.
    pub admin: bool,
    pub tiles: Vec<UserTile>,
}

#[derive(Debug, serde::Serialize)]
pub struct UserTile {
    pub id: String,
    pub module: String,
    pub title: String,
    /// False while the tile is switched off, when nobody can use it.
    pub enabled: bool,
    /// False when the panel config does not list the tile.
    pub on_panel: bool,
    pub reasons: Vec<Reason>,
}

/// Each tile of the build the user has a grant for, and why; `None` when
/// there is no such user. The account's status is not looked at.
pub async fn user_tiles(
    pool: &PgPool,
    modules: &[skali_module_api::Module],
    layout: &PanelLayout,
    user: store::UserId,
    language: Language,
) -> Result<Option<UserTiles>, sqlx::Error> {
    let Some(admin) = store::admin_flag(pool, user).await? else {
        return Ok(None);
    };
    let groups = store::groups_of(pool, user).await?;
    let tiles = list_tiles(pool, modules, layout, Some(language))
        .await?
        .into_iter()
        .filter_map(|tile| {
            let reasons = tile_reasons(user, &groups, tile.rule.as_ref(), &tile.grants);
            (!reasons.is_empty()).then_some(UserTile {
                id: tile.id,
                module: tile.module,
                title: tile.title,
                enabled: tile.enabled,
                on_panel: tile.on_panel,
                reasons,
            })
        })
        .collect();
    Ok(Some(UserTiles { admin, tiles }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testdb::TestDb;
    use chrono::Utc;
    use sqlx::Row;

    async fn migrated() -> (TestDb, sqlx::PgPool) {
        let db = TestDb::new().await;
        crate::database::migrate_command(Some(&db.url()), &[])
            .await
            .unwrap();
        let pool = db.pool().await;
        (db, pool)
    }

    #[tokio::test]
    async fn creating_an_admin_prints_a_setup_link_and_sets_the_admin_flag() {
        let (_db, pool) = migrated().await;
        let link = create(
            &pool,
            "Ann@Club.example",
            None,
            "https://club.example",
            Utc::now(),
        )
        .await
        .unwrap();
        assert!(link.starts_with("https://club.example/setup#"), "{link}");
        let row = sqlx::query("SELECT is_admin, email, display_name FROM skali.users")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert!(row.get::<bool, _>("is_admin"));
        assert_eq!(row.get::<String, _>("email"), "ann@club.example");
        assert_eq!(row.get::<String, _>("display_name"), "Ann");
    }

    #[tokio::test]
    async fn bootstrap_with_no_admin_creates_one_and_returns_the_link() {
        let (_db, pool) = migrated().await;
        let link = bootstrap(
            &pool,
            "ann@club.example",
            "https://club.example",
            Utc::now(),
        )
        .await
        .unwrap();
        assert!(link.unwrap().starts_with("https://club.example/setup#"));
        let admins: i64 = sqlx::query_scalar("SELECT count(*) FROM skali.users WHERE is_admin")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(admins, 1);
    }

    #[tokio::test]
    async fn bootstrap_with_no_admin_is_audited_as_done_by_the_system() {
        let (_db, pool) = migrated().await;
        bootstrap(
            &pool,
            "ann@club.example",
            "https://club.example",
            Utc::now(),
        )
        .await
        .unwrap();
        let filter = audit::Filter {
            action: Some("admin.bootstrapped".into()),
            limit: 10,
            ..Default::default()
        };
        let entries = audit::list(&pool, &filter).await.unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].actor_kind, "system");
    }

    #[tokio::test]
    async fn bootstrap_with_an_admin_present_creates_nothing_and_returns_no_link() {
        let (_db, pool) = migrated().await;
        create(
            &pool,
            "ann@club.example",
            None,
            "https://club.example",
            Utc::now(),
        )
        .await
        .unwrap();
        let link = bootstrap(
            &pool,
            "bob@club.example",
            "https://club.example",
            Utc::now(),
        )
        .await
        .unwrap();
        assert!(link.is_none());
        let users: i64 = sqlx::query_scalar("SELECT count(*) FROM skali.users")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(users, 1);
    }

    #[tokio::test]
    async fn two_concurrent_attempts_to_remove_the_last_two_admins_leave_one() {
        let (_db, pool) = migrated().await;
        let mut ids = Vec::new();
        for email in ["ann@club.example", "bob@club.example"] {
            let id = store::create_or_get_user(&pool, email, None).await.unwrap();
            store::set_admin(&pool, id).await.unwrap();
            store::set_password_hash(&pool, id, "hash").await.unwrap();
            store::set_status(&pool, id, store::Status::Active)
                .await
                .unwrap();
            ids.push(id);
        }
        let mut worst = i64::MAX;
        for _ in 0..30 {
            for id in &ids {
                store::set_admin(&pool, *id).await.unwrap();
            }
            let _ = tokio::join!(
                set_admin(&pool, ids[0], ids[1], false, None),
                set_admin(&pool, ids[1], ids[0], false, None),
            );
            let admins: i64 = sqlx::query_scalar("SELECT count(*) FROM skali.users WHERE is_admin")
                .fetch_one(&pool)
                .await
                .unwrap();
            worst = worst.min(admins);
        }
        assert_eq!(worst, 1);
    }

    #[tokio::test]
    async fn two_admins_deleting_each_other_at_once_leave_one() {
        let (_db, pool) = migrated().await;
        let mut outcomes = Vec::new();
        for round in 0..30 {
            // A deletion is permanent, so each round has a fresh pair;
            // the survivor of the last one steps down.
            sqlx::query("UPDATE skali.users SET is_admin = false")
                .execute(&pool)
                .await
                .unwrap();
            let mut ids = Vec::new();
            for name in ["ann", "bob"] {
                let email = format!("{name}{round}@club.example");
                let id = store::create_or_get_user(&pool, &email, None)
                    .await
                    .unwrap();
                store::set_admin(&pool, id).await.unwrap();
                ids.push(id);
            }
            let (first, second) = tokio::join!(
                delete_user(&pool, &[], ids[0], ids[1], None),
                delete_user(&pool, &[], ids[1], ids[0], None),
            );
            let admins: i64 = sqlx::query_scalar(
                "SELECT count(*) FROM skali.users WHERE is_admin AND status = 'active'",
            )
            .fetch_one(&pool)
            .await
            .unwrap();
            let mut pair = [first.unwrap(), second.unwrap()];
            pair.sort_by_key(|outcome| *outcome != store::Erasure::Done);
            outcomes.push((admins, pair));
        }
        let one_each = (1, [store::Erasure::Done, store::Erasure::LastAdmin]);
        assert_eq!(outcomes, vec![one_each; 30]);
    }
}
