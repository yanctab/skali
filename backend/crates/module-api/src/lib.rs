//! The contract between skali and a tile.
//!
//! A tile is a crate that exposes `pub fn module() -> Module`. The
//! descriptor is plain data: skali reads it to build the panel, check
//! permissions and describe a build (`skali describe --json`).
//!
//! A tile depends on this crate only, never on skali's internals.
//!
//! # Migrations
//!
//! A tile keeps its schema steps as SQL files in a `migrations/` folder
//! next to its `Cargo.toml` and embeds them at compile time with
//! `.migrations(skali_module_api::embed_migrations!("migrations"))`. The
//! built program contains the SQL and never reads the files at run time.
//!
//! The crate also has a `build.rs`, so that cargo rebuilds it when a file is
//! added to the folder, renamed or removed (`just new-tile` writes it):
//!
//! ```ignore
//! fn main() {
//!     println!("cargo:rerun-if-changed=migrations");
//! }
//! ```
//!
//! The file-name convention is `<version>_<description>.sql`: the version
//! is a positive integer (by habit four digits, `0001`), the description
//! uses lowercase letters, digits and underscores, and underscores read
//! as spaces. `0001_create_greeting.sql` is migration 1, "create
//! greeting". Migrations apply in ascending version order. A file that
//! does not follow the convention fails the build, and the message names
//! the file.
//!
//! # Routes
//!
//! A tile declares its routes on the descriptor, each with one of its
//! permissions: `.routes([Route::get("/greeting", "read", greeting)])`.
//! skali mounts them under `/api/modules/<id>` and checks the permission
//! before the handler runs. A handler is an ordinary Axum handler; Axum
//! is re-exported as [`axum`], so a tile needs no dependency of its own.
//!
//! # Commands
//!
//! A tile declares its commands the same way, each with one of its
//! permissions: `.commands([Command::new(clap::Command::new("seasons"),
//! "configure", seasons)])`. skali mounts them as `skali <id> ...`, runs one
//! as the user given with `--as`, and checks the permission first. clap is
//! re-exported as [`clap`], for its builder.
//!
//! # The tick
//!
//! A tile with work to do without anyone asking declares one tick function:
//! `.tick(run_due)`, where `async fn run_due(ctx: Ctx) -> TickResult`.
//! `skali tick` calls each module's function once, one after the other,
//! whether its tiles are on or off, and ends. Nothing runs in between and
//! skali stores no schedules: the module decides what is due, and guards
//! itself against two ticks at once. The context is the system's
//! ([`Actor::System`]): it may do every action of this module, on every
//! scope, and nothing else, and it has no user. A failure the module records
//! itself is not an error; one it returns, or a panic, makes `skali tick`
//! exit non-zero after the other modules have had their turn.
//!
//! # A deleted account
//!
//! A module that stores what a person has written or chosen about themselves
//! declares one function, `.on_user_deleted(forget)`, where `async fn
//! forget(db: &mut PgConnection, user: UserId) -> DeletionResult` (ADR 0037
//! §5). skali runs it inside the transaction that erases the account, with
//! the module's schema as search path, whether the module's tiles are on or
//! off. It removes what is about the person, changes the module's own tables
//! only and calls nothing outside the database. An error or a panic stops the
//! deletion: nothing is erased, and whoever deletes is told which module
//! failed. An id that only says who did something may stay.
//!
//! # A note on a tile's card
//!
//! A tile may say one short thing about itself on its card on the panel:
//! `.tile_note("notes", note)`, where `async fn note(ctx: Ctx) ->
//! Option<TileNote>` (ADR 0034 §1). skali calls it each time the panel is
//! read, with the context of whoever looks, and only for a tile that is on
//! their panel and that they may use. A tile granted to the public is used by
//! visitors too, so the note says only what the one looking may know: ask
//! [`Ctx::authorize`] for the action the note is about. A hook that takes over
//! 200 ms, or panics, gives no note.
//!
//! # MCP tools
//!
//! A tile declares the tools it offers to an LLM, each with one of its
//! permissions: `.tools([Tool::new("search_notes", "Searches the notes",
//! input_schema, "read", search)])`. skali checks the permission before the
//! handler runs, as for a route. All modules of a build share the tool
//! names, and a name is 1 to 64 characters of letters, digits, `_` and
//! `-`. `skali mcp list` and `skali mcp call` try them from the command
//! line.
//!
//! # Modules that need each other
//!
//! A module that offers data to another has a small crate with the name of the
//! offer and the types of its answer, an [`Offer`]. It declares
//! `.offers(Roster, roster)`, the other module `.needs(Roster)` and asks with
//! `ctx.ask(Roster).await?` (ADR 0036). Both depend on the offer crate, never
//! on each other.
//!
//! # The context
//!
//! A handler, command or tick that takes a [`Ctx`] gets eleven things: who is acting
//! ([`Ctx::actor`]), the permission check for a further action
//! ([`Ctx::authorize`]), the database ([`Ctx::db`]), the audit log
//! ([`Ctx::audit`]), the display names of users by their ids
//! ([`Ctx::display_names`]), the list of users and the registering of one
//! ([`Ctx::users`], ADR 0037), outgoing mail ([`Ctx::mail`], ADR 0031), also
//! to every admin ([`Outgoing::send_to_admins`]), to users by their ids
//! ([`Outgoing::send_to_users`]) and with the sender to answer
//! ([`Outgoing::reply_to_actor`], ADR 0037), skali's one timezone
//! ([`Ctx::timezone`], ADR 0030), the language in force ([`Ctx::language`],
//! ADR 0032), the address of a page ([`Ctx::page_url`], ADR 0034) and what
//! other modules offer ([`Ctx::ask`], ADR 0036). The database is skali's
//! one pool; a tile names its tables with its schema, which is its id
//! (`hello.greeting`). sqlx is re-exported as [`sqlx`].

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub use axum;
pub use clap;
pub use serde;
pub use serde_json;
pub use sqlx;

mod command;
mod ctx;
mod deletion;
mod mail;
mod note;
mod offer;
mod tick;
mod tool;
mod users;

pub use command::{Command, CommandResult};
pub use ctx::{
    Actor, AddressRead, Audit, AuditError, Authorize, Ctx, Directory, DisplayNames, Language,
    Refused, Scope, ScopedRole, Timezone, User, UserId,
};
pub use deletion::{DeletionResult, ForgetUser, UserDeletedHook};
pub use mail::{
    well_formed_address, Attachment, Mail, MailError, MailState, MailToAdmins, MailToUser, Mailer,
    Outgoing, Sender, SenderRead, Sent, SentEach, SentToUsers, StateRead,
};
pub use note::{NoteHook, NoteTone, TileNote};
pub use offer::{AskError, Offer, Offered};
pub use skali_module_api_macros::embed_migrations;
pub use tick::{Tick, TickResult};
pub use tool::{Tool, ToolResult};
pub use users::{ListedUser, UserStatus, Users, UsersError};

/// Who may perform an action.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Rule {
    /// Anyone, logged in or not. Only for actions that read.
    Public,
    /// Any logged-in user.
    LoggedIn,
    /// Users with a role, for example `office`.
    Role { role: String },
    /// Users with a role on one specific thing, for example `coach` of a
    /// `team`.
    Scoped { role: String, scope_type: String },
}

impl Rule {
    pub fn role(role: impl Into<String>) -> Self {
        Rule::Role { role: role.into() }
    }

    pub fn scoped(role: impl Into<String>, scope_type: impl Into<String>) -> Self {
        Rule::Scoped {
            role: role.into(),
            scope_type: scope_type.into(),
        }
    }
}

/// An action a tile declares, with the rule for who may do it.
///
/// The action is named without the tile id (`match.read`); its full name
/// is `<tile id>.<action>` (`matchcalendar.match.read`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Permission {
    pub action: String,
    pub rule: Rule,
    /// The tile the action belongs to: that tile has to be granted to
    /// the caller. A module with one tile need not name it. Not
    /// serialized here; `describe` gives the tile it resolves to.
    #[serde(skip)]
    pub tile: Option<String>,
}

impl Permission {
    pub fn new(action: impl Into<String>, rule: Rule) -> Self {
        Permission {
            action: action.into(),
            rule,
            tile: None,
        }
    }

    /// Names the tile this action belongs to. Needed when the module has
    /// several tiles.
    pub fn tile(mut self, tile: impl Into<String>) -> Self {
        self.tile = Some(tile.into());
        self
    }
}

/// How a tile shows on the panel to someone who may not use it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Visibility {
    /// Shown, but not usable.
    #[default]
    Locked,
    /// Not shown at all.
    Hidden,
}

/// One tile on the panel.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Tile {
    pub id: String,
    pub title: String,
    pub description: String,
    /// The title in other languages, by their codes; see [`Tile::title_in`].
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub titles: BTreeMap<String, String>,
    /// The description in other languages, by their codes.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub descriptions: BTreeMap<String, String>,
    /// A Lucide icon name, for example `calendar-days`; none by default.
    pub icon: Option<String>,
    /// Full name of the permission that makes the tile usable.
    pub available_with: Option<String>,
    /// The page the tile opens.
    pub route: Option<String>,
    pub visibility: Visibility,
}

impl Tile {
    pub fn new(id: impl Into<String>) -> Self {
        Tile {
            id: id.into(),
            title: String::new(),
            description: String::new(),
            titles: BTreeMap::new(),
            descriptions: BTreeMap::new(),
            icon: None,
            available_with: None,
            route: None,
            visibility: Visibility::default(),
        }
    }

    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = title.into();
        self
    }

    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.description = description.into();
        self
    }

    /// The title in another language, by its code, for example `sv`.
    /// [`Tile::title`] stays the one for every language not given.
    pub fn title_in(mut self, language: impl Into<String>, title: impl Into<String>) -> Self {
        self.titles.insert(language.into(), title.into());
        self
    }

    /// The description in another language, see [`Tile::title_in`].
    pub fn description_in(
        mut self,
        language: impl Into<String>,
        description: impl Into<String>,
    ) -> Self {
        self.descriptions
            .insert(language.into(), description.into());
        self
    }

    /// The title in the language with this code, else the plain one.
    pub fn title_for(&self, language: &str) -> &str {
        self.titles.get(language).unwrap_or(&self.title)
    }

    /// The description in the language with this code, else the plain one.
    pub fn description_for(&self, language: &str) -> &str {
        self.descriptions.get(language).unwrap_or(&self.description)
    }

    pub fn icon(mut self, icon: impl Into<String>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    pub fn available_with(mut self, permission: impl Into<String>) -> Self {
        self.available_with = Some(permission.into());
        self
    }

    pub fn route(mut self, route: impl Into<String>) -> Self {
        self.route = Some(route.into());
        self
    }

    pub fn visibility(mut self, visibility: Visibility) -> Self {
        self.visibility = visibility;
        self
    }
}

/// The reserved id of the platform's own database schema; no tile may use it.
pub const PLATFORM_ID: &str = "skali";

/// One step of a tile's database schema, as plain data. The SQL is
/// applied by skali and never serialized, so `describe` does not print it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Migration {
    /// A positive integer; migrations apply in ascending order.
    pub version: u32,
    pub description: String,
    #[serde(skip)]
    pub sql: String,
}

impl Migration {
    pub fn new(version: u32, description: impl Into<String>, sql: impl Into<String>) -> Self {
        Migration {
            version,
            description: description.into(),
            sql: sql.into(),
        }
    }
}

/// The HTTP method of a route.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum Method {
    Get,
    Post,
    Put,
    Patch,
    Delete,
}

impl Method {
    pub fn as_str(self) -> &'static str {
        match self {
            Method::Get => "GET",
            Method::Post => "POST",
            Method::Put => "PUT",
            Method::Patch => "PATCH",
            Method::Delete => "DELETE",
        }
    }
}

impl std::fmt::Display for Method {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// One route of a tile. It cannot be made without the permission that
/// guards it; skali checks that permission before the handler runs.
#[derive(Clone)]
pub struct Route {
    pub method: Method,
    /// The path inside the tile, starting with `/`. skali serves it at
    /// `/api/modules/<id><path>`.
    pub path: String,
    /// One of the tile's own actions, named without the tile id (`read`).
    pub permission: String,
    handler: axum::routing::MethodRouter,
}

impl Route {
    pub fn get<H, T>(path: impl Into<String>, permission: impl Into<String>, handler: H) -> Self
    where
        H: axum::handler::Handler<T, ()>,
        T: 'static,
    {
        Route::new(Method::Get, path, permission, axum::routing::get(handler))
    }

    pub fn post<H, T>(path: impl Into<String>, permission: impl Into<String>, handler: H) -> Self
    where
        H: axum::handler::Handler<T, ()>,
        T: 'static,
    {
        Route::new(Method::Post, path, permission, axum::routing::post(handler))
    }

    pub fn put<H, T>(path: impl Into<String>, permission: impl Into<String>, handler: H) -> Self
    where
        H: axum::handler::Handler<T, ()>,
        T: 'static,
    {
        Route::new(Method::Put, path, permission, axum::routing::put(handler))
    }

    pub fn patch<H, T>(path: impl Into<String>, permission: impl Into<String>, handler: H) -> Self
    where
        H: axum::handler::Handler<T, ()>,
        T: 'static,
    {
        Route::new(
            Method::Patch,
            path,
            permission,
            axum::routing::patch(handler),
        )
    }

    pub fn delete<H, T>(path: impl Into<String>, permission: impl Into<String>, handler: H) -> Self
    where
        H: axum::handler::Handler<T, ()>,
        T: 'static,
    {
        Route::new(
            Method::Delete,
            path,
            permission,
            axum::routing::delete(handler),
        )
    }

    fn new(
        method: Method,
        path: impl Into<String>,
        permission: impl Into<String>,
        handler: axum::routing::MethodRouter,
    ) -> Self {
        Route {
            method,
            path: path.into(),
            permission: permission.into(),
            handler,
        }
    }

    /// The handler, for skali to mount.
    pub fn handler(&self) -> axum::routing::MethodRouter {
        self.handler.clone()
    }
}

impl std::fmt::Debug for Route {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Route")
            .field("method", &self.method)
            .field("path", &self.path)
            .field("permission", &self.permission)
            .finish_non_exhaustive()
    }
}

/// Two routes are the same when they declare the same thing; handlers
/// cannot be compared.
impl PartialEq for Route {
    fn eq(&self, other: &Self) -> bool {
        (self.method, &self.path, &self.permission)
            == (other.method, &other.path, &other.permission)
    }
}

impl Eq for Route {}

/// The reserved role of administrators; no tile rule may name it.
pub const ADMIN_ROLE: &str = "admin";

/// A kind of thing a role can be held on, for example a `team`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ScopeType {
    pub id: String,
    pub title: String,
}

impl ScopeType {
    pub fn new(id: impl Into<String>, title: impl Into<String>) -> Self {
        ScopeType {
            id: id.into(),
            title: title.into(),
        }
    }
}

/// What a tile crate declares about itself.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Module {
    /// A stable slug. It is the URL prefix, the database schema name, the
    /// permission prefix and the CLI subcommand, and never changes once
    /// the tile is deployed.
    pub id: String,
    pub version: String,
    pub tiles: Vec<Tile>,
    pub permissions: Vec<Permission>,
    pub scope_types: Vec<ScopeType>,
    pub migrations: Vec<Migration>,
    /// Not serialized here; `describe` lists them with their full paths.
    #[serde(skip)]
    pub routes: Vec<Route>,
    /// Not serialized here; `describe` lists them with their full names.
    #[serde(skip)]
    pub commands: Vec<Command>,
    /// Not serialized here; `describe` lists them.
    #[serde(skip)]
    pub tools: Vec<Tool>,
    /// What `skali tick` calls; `describe` says whether there is one.
    #[serde(skip)]
    pub tick: Option<Tick>,
    #[serde(skip)]
    pub notes: Vec<NoteHook>,
    /// What skali calls when an account is deleted.
    #[serde(skip)]
    pub user_deleted: Option<UserDeletedHook>,
    /// The offers of other modules it cannot do without, by name (ADR 0036).
    pub needs: Vec<String>,
    /// What it offers other modules.
    pub offers: Vec<Offered>,
}

impl Module {
    pub fn new(id: impl Into<String>) -> Self {
        Module {
            id: id.into(),
            version: "0.0.0".to_string(),
            tiles: Vec::new(),
            permissions: Vec::new(),
            scope_types: Vec::new(),
            migrations: Vec::new(),
            routes: Vec::new(),
            commands: Vec::new(),
            tools: Vec::new(),
            tick: None,
            notes: Vec::new(),
            user_deleted: None,
            needs: Vec::new(),
            offers: Vec::new(),
        }
    }

    /// The tile crate's version: `.version(env!("CARGO_PKG_VERSION"))`.
    pub fn version(mut self, version: impl Into<String>) -> Self {
        self.version = version.into();
        self
    }

    pub fn tile(mut self, tile: Tile) -> Self {
        self.tiles.push(tile);
        self
    }

    pub fn permissions(mut self, permissions: impl IntoIterator<Item = Permission>) -> Self {
        self.permissions.extend(permissions);
        self
    }

    pub fn scope_types(mut self, scope_types: impl IntoIterator<Item = ScopeType>) -> Self {
        self.scope_types.extend(scope_types);
        self
    }

    pub fn migrations(mut self, migrations: impl IntoIterator<Item = Migration>) -> Self {
        self.migrations.extend(migrations);
        self
    }

    pub fn routes(mut self, routes: impl IntoIterator<Item = Route>) -> Self {
        self.routes.extend(routes);
        self
    }

    pub fn commands(mut self, commands: impl IntoIterator<Item = Command>) -> Self {
        self.commands.extend(commands);
        self
    }

    pub fn tools(mut self, tools: impl IntoIterator<Item = Tool>) -> Self {
        self.tools.extend(tools);
        self
    }

    /// The function `skali tick` calls, with the context of the system. A
    /// module has at most one: a second call replaces the first.
    pub fn tick<H, F>(mut self, handler: H) -> Self
    where
        H: Fn(Ctx) -> F + Send + Sync + 'static,
        F: std::future::Future<Output = TickResult> + Send + 'static,
    {
        self.tick = Some(Tick::new(handler));
        self
    }

    /// The function skali calls when an account is deleted, see the crate
    /// docs. A module has at most one: a second call replaces the first.
    pub fn on_user_deleted<H>(mut self, handler: H) -> Self
    where
        H: for<'a> ForgetUser<'a> + Send + Sync + 'static,
    {
        self.user_deleted = Some(UserDeletedHook::new(handler));
        self
    }

    /// Says that the module asks for `offer`, which another module has to
    /// offer: a build where none does is refused.
    pub fn needs<O: Offer>(mut self, _offer: O) -> Self {
        self.needs.push(O::NAME.to_string());
        self
    }

    /// Offers `offer` to the modules that need it. The function gets the
    /// database pool and nothing of who asks, reads the module's own tables
    /// only and changes nothing (ADR 0036 §4).
    pub fn offers<O, H, F>(mut self, _offer: O, handler: H) -> Self
    where
        O: Offer,
        H: Fn(sqlx::PgPool) -> F + Send + Sync + 'static,
        F: std::future::Future<Output = Result<O::Answer, sqlx::Error>> + Send + 'static,
    {
        self.offers.push(Offered::new::<O, _, _>(handler));
        self
    }

    /// The note on the card of the tile with the id `tile`, see the crate
    /// docs.
    pub fn tile_note<H, F>(mut self, tile: impl Into<String>, handler: H) -> Self
    where
        H: Fn(Ctx) -> F + Send + Sync + 'static,
        F: std::future::Future<Output = Option<TileNote>> + Send + 'static,
    {
        self.notes.push(NoteHook::new(tile.into(), handler));
        self
    }

    pub fn roles(&self) -> Vec<&str> {
        let mut roles: Vec<&str> = Vec::new();
        for permission in &self.permissions {
            if let Rule::Role { role } | Rule::Scoped { role, .. } = &permission.rule {
                if !roles.contains(&role.as_str()) {
                    roles.push(role);
                }
            }
        }
        roles
    }

    /// The full name of one of this module's actions.
    pub fn permission_name(&self, action: &str) -> String {
        format!("{}.{}", self.id, action)
    }

    /// The tile an action belongs to: the one its permission names, or
    /// the module's only tile when it names none. `None` when the
    /// permission is not declared, names a tile the module does not
    /// have, or names none while the module has no or several tiles.
    pub fn tile_of(&self, full_name: &str) -> Option<&Tile> {
        let action = full_name.strip_prefix(&self.id)?.strip_prefix('.')?;
        let permission = self.permissions.iter().find(|p| p.action == action)?;
        match (&permission.tile, self.tiles.as_slice()) {
            (Some(id), tiles) => tiles.iter().find(|tile| tile.id == *id),
            (None, [only]) => Some(only),
            (None, _) => None,
        }
    }

    /// The rule for a permission given by its full name, if this module
    /// declares it.
    pub fn rule_for(&self, full_name: &str) -> Option<&Rule> {
        let action = full_name.strip_prefix(&self.id)?.strip_prefix('.')?;
        self.permissions
            .iter()
            .find(|p| p.action == action)
            .map(|p| &p.rule)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn calendar() -> Module {
        Module::new("matchcalendar")
            .version("1.2.3")
            .tile(
                Tile::new("matchcalendar")
                    .title("Match calendar")
                    .icon("calendar-days")
                    .available_with("matchcalendar.match.read")
                    .route("/matchcalendar"),
            )
            .permissions([
                Permission::new("match.read", Rule::Public),
                Permission::new("reschedule.suggest", Rule::scoped("coach", "team")),
            ])
    }

    #[test]
    fn an_action_belongs_to_the_tile_it_names_or_to_the_only_tile() {
        let one = calendar();
        let two = Module::new("games")
            .tile(Tile::new("games"))
            .tile(Tile::new("games-admin"))
            .permissions([
                Permission::new("read", Rule::LoggedIn).tile("games"),
                Permission::new("configure", Rule::LoggedIn).tile("games-admin"),
                Permission::new("loose", Rule::LoggedIn),
                Permission::new("lost", Rule::LoggedIn).tile("other"),
            ]);
        let id = |tile: Option<&Tile>| tile.map(|tile| tile.id.clone());
        assert_eq!(
            (
                id(one.tile_of("matchcalendar.match.read")),
                id(two.tile_of("games.read")),
                id(two.tile_of("games.configure")),
                id(two.tile_of("games.loose")),
                id(two.tile_of("games.lost")),
                id(two.tile_of("games.unknown")),
            ),
            (
                Some("matchcalendar".to_string()),
                Some("games".to_string()),
                Some("games-admin".to_string()),
                None,
                None,
                None
            )
        );
    }

    #[test]
    fn a_permission_is_found_by_its_full_name() {
        let module = calendar();
        assert_eq!(
            module.rule_for("matchcalendar.match.read"),
            Some(&Rule::Public)
        );
        assert_eq!(
            module.rule_for("matchcalendar.reschedule.suggest"),
            Some(&Rule::scoped("coach", "team"))
        );
    }

    #[test]
    fn a_permission_of_another_module_is_not_found() {
        let module = calendar();
        assert_eq!(module.rule_for("other.match.read"), None);
        assert_eq!(module.rule_for("matchcalendarx.match.read"), None);
        assert_eq!(module.rule_for("matchcalendar.unknown"), None);
    }

    #[test]
    fn a_tile_is_locked_by_default_when_not_permitted() {
        assert_eq!(Tile::new("t").visibility, Visibility::Locked);
    }

    #[test]
    fn the_descriptor_serializes_as_plain_data() {
        let json = serde_json::to_value(calendar()).unwrap();
        assert_eq!(json["id"], "matchcalendar");
        assert_eq!(json["version"], "1.2.3");
        assert_eq!(json["tiles"][0]["icon"], "calendar-days");
        assert_eq!(json["permissions"][0]["rule"]["kind"], "public");
        assert_eq!(json["permissions"][1]["rule"]["scope_type"], "team");
    }

    #[test]
    fn a_module_declares_scope_types_and_lists_the_roles_its_rules_use() {
        let module = Module::new("t")
            .scope_types([ScopeType::new("team", "Team")])
            .permissions([
                Permission::new("a", Rule::Public),
                Permission::new("b", Rule::role("office")),
                Permission::new("c", Rule::scoped("coach", "team")),
                Permission::new("d", Rule::role("office")),
            ]);
        let json = serde_json::to_value(&module).unwrap();
        assert_eq!(json["scope_types"][0]["id"], "team");
        assert_eq!(json["scope_types"][0]["title"], "Team");
        assert_eq!(module.roles(), vec!["office", "coach"]);
    }

    #[test]
    fn a_module_declares_ordered_migrations_and_defaults_to_none() {
        assert!(Module::new("t").migrations.is_empty());
        let module = Module::new("t").migrations([
            Migration::new(1, "create tables", "CREATE TABLE a ();"),
            Migration::new(2, "add column", "ALTER TABLE a ADD b int;"),
        ]);
        let json = serde_json::to_value(module).unwrap();
        assert_eq!(json["migrations"][0]["version"], 1);
        assert_eq!(json["migrations"][1]["description"], "add column");
        assert!(json["migrations"][0].get("sql").is_none());
    }
}
