//! What skali hands a tile's handler, command or tick: who is acting, the permission
//! check, the database, the audit call, the lookup of display names and the mail call.

use std::collections::HashMap;
use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use axum::extract::FromRequestParts;
use axum::http::request::Parts;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::Serialize;

use crate::mail::{Mailer, Outgoing};
use crate::offer::{AskError, Offer, Offered};
use crate::users::{ListedUser, Users, UsersError};

pub type UserId = i64;

/// A role held on one thing, such as coach of the team `u12-white`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ScopedRole {
    pub role: String,
    pub scope_type: String,
    pub scope_id: String,
}

/// A logged-in user.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct User {
    pub id: UserId,
    pub email: String,
    pub display_name: String,
    pub is_admin: bool,
    /// The names of the groups the user is in.
    pub groups: Vec<String>,
    pub scoped_roles: Vec<ScopedRole>,
}

/// Who is acting.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Actor {
    /// A visitor who is not logged in.
    Anonymous,
    User(User),
    /// skali itself, running the module's tick (`skali tick`). No request,
    /// command or MCP call is ever the system. It may do every action of
    /// the module whose tick is running and nothing else.
    System,
}

impl Actor {
    /// The logged-in user, if there is one: none for a visitor and for the
    /// system, which has no id, email or groups.
    pub fn user(&self) -> Option<&User> {
        match self {
            Actor::Anonymous | Actor::System => None,
            Actor::User(user) => Some(user),
        }
    }
}

/// One thing an action is done on, such as the team `u12-white`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Scope {
    pub scope_type: String,
    pub scope_id: String,
}

impl Scope {
    pub fn new(scope_type: impl Into<String>, scope_id: impl Into<String>) -> Self {
        Scope {
            scope_type: scope_type.into(),
            scope_id: scope_id.into(),
        }
    }
}

/// Why an action was refused. As a response it is what skali itself
/// answers: the status and `{"reason": "..."}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refused {
    /// 401: the visitor has to log in.
    LoginRequired,
    /// 403: logged in, but not permitted.
    Forbidden,
    /// 404: the tile is turned off.
    NotFound,
}

impl Refused {
    pub fn status(self) -> StatusCode {
        match self {
            Refused::LoginRequired => StatusCode::UNAUTHORIZED,
            Refused::Forbidden => StatusCode::FORBIDDEN,
            Refused::NotFound => StatusCode::NOT_FOUND,
        }
    }

    pub fn reason(self) -> &'static str {
        match self {
            Refused::LoginRequired => "login_required",
            Refused::Forbidden => "forbidden",
            Refused::NotFound => "not_found",
        }
    }
}

impl IntoResponse for Refused {
    fn into_response(self) -> Response {
        let body = serde_json::json!({ "reason": self.reason() });
        (self.status(), Json(body)).into_response()
    }
}

/// The permission check, provided by skali. A tile uses it through
/// [`Ctx::authorize`] and never implements it.
pub trait Authorize: Send + Sync {
    fn authorize<'a>(
        &'a self,
        action: &'a str,
        scope: Option<&'a Scope>,
    ) -> Pin<Box<dyn Future<Output = Result<(), Refused>> + Send + 'a>>;
}

/// Why an audit entry was not written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuditError {
    /// The action's name does not start with the module's id.
    ForeignAction,
    /// The log could not be written.
    NotWritten,
}

/// The audit log, provided by skali. A tile writes to it through
/// [`Ctx::audit`] and never implements it.
pub trait Audit: Send + Sync {
    fn record<'a>(
        &'a self,
        action: &'a str,
        target: Option<(&'a str, &'a str)>,
        details: serde_json::Value,
    ) -> Pin<Box<dyn Future<Output = Result<(), AuditError>> + Send + 'a>>;
}

/// A display name for each user id asked for.
pub type DisplayNames = HashMap<UserId, String>;

/// What a read of users' addresses ends with.
pub type AddressRead<'a> =
    Pin<Box<dyn Future<Output = Result<HashMap<UserId, String>, sqlx::Error>> + Send + 'a>>;

/// The users as a tile may know them, provided by skali. A tile asks through
/// [`Ctx::display_names`] and [`Ctx::users`] and never implements it.
pub trait Directory: Send + Sync {
    fn display_names<'a>(
        &'a self,
        ids: &'a [UserId],
        language: Language,
    ) -> Pin<Box<dyn Future<Output = Result<DisplayNames, sqlx::Error>> + Send + 'a>>;

    /// See [`Users::list`].
    fn list_users<'a>(
        &'a self,
        like: Option<&'a str>,
    ) -> Pin<Box<dyn Future<Output = Result<Vec<ListedUser>, UsersError>> + Send + 'a>>;

    /// See [`Users::holding`].
    fn users_holding<'a>(
        &'a self,
        tile: &'a str,
    ) -> Pin<Box<dyn Future<Output = Result<Vec<ListedUser>, UsersError>> + Send + 'a>>;

    /// See [`Users::register`].
    fn register_user<'a>(
        &'a self,
        name: &'a str,
    ) -> Pin<Box<dyn Future<Output = Result<UserId, UsersError>> + Send + 'a>>;

    /// The address of each of these users who has one and gets mail: invited
    /// or active. It is for [`Outgoing::send_to_users`]; a tile cannot ask.
    fn user_addresses<'a>(&'a self, ids: &'a [UserId]) -> AddressRead<'a>;

    /// The addresses of the active admins, by user id. It is for
    /// [`Outgoing::send_to_admins`]; a tile cannot ask.
    fn admin_addresses(
        &self,
    ) -> Pin<Box<dyn Future<Output = Result<Vec<String>, sqlx::Error>> + Send + '_>>;
}

/// skali's one timezone, as an admin has set it (ADR 0030): a name from the
/// tz database, checked by skali. A tile that needs local times parses the
/// name with a library of its own choice.
#[derive(Debug, Clone)]
pub struct Timezone(String);

impl Timezone {
    /// Made by skali from a name it has checked; a tile receives it from
    /// [`Ctx::timezone`].
    #[doc(hidden)]
    pub fn new(name: String) -> Self {
        Timezone(name)
    }

    /// The tz database's name of the zone, such as `Europe/Stockholm`.
    pub fn name(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Timezone {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// The language in force in the deployment (ADR 0032): what a tile writes on
/// the server for people to read is in it. A tile keeps such texts as typed
/// Rust, one value per language, and takes the one of the language with
/// [`Language::pick`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Language(&'static str);

impl Language {
    /// Made by skali from a language it has; a tile receives it from
    /// [`Ctx::language`].
    #[doc(hidden)]
    pub fn new(code: &'static str) -> Self {
        Language(code)
    }

    /// The language's code, `en` or `sv`.
    pub fn code(self) -> &'static str {
        self.0
    }

    /// The one of the values that is in this language. Every language skali
    /// ships has to be given, so none can be forgotten; a further language
    /// may take English.
    pub fn pick<T>(self, en: T, sv: T) -> T {
        match self.0 {
            "sv" => sv,
            _ => en,
        }
    }
}

/// The context of one request to a tile's route, of one command or of the
/// module's tick. A
/// handler takes it as an argument: `async fn greeting(ctx: Ctx) -> ...`.
#[derive(Clone)]
pub struct Ctx {
    actor: Actor,
    db: sqlx::PgPool,
    checks: Arc<dyn Authorize>,
    log: Arc<dyn Audit>,
    directory: Arc<dyn Directory>,
    mailer: Arc<dyn Mailer>,
    timezone: Timezone,
    language: Language,
    /// Empty when the deployment has none.
    public_url: String,
    /// What the module has declared that it needs, and what the build offers.
    needs: Arc<[String]>,
    offers: Arc<[Offered]>,
}

impl Ctx {
    /// Made by skali for each request, command and tick; a tile receives it.
    // One argument for each thing the context gives (ADR 0012)
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        actor: Actor,
        db: sqlx::PgPool,
        checks: Arc<dyn Authorize>,
        log: Arc<dyn Audit>,
        directory: Arc<dyn Directory>,
        mailer: Arc<dyn Mailer>,
        timezone: Timezone,
        language: Language,
        public_url: String,
    ) -> Self {
        Ctx {
            actor,
            db,
            checks,
            log,
            directory,
            mailer,
            timezone,
            language,
            public_url,
            needs: Arc::new([]),
            offers: Arc::new([]),
        }
    }

    /// Given by skali: what the module needs and what the build's modules
    /// offer, for [`Ctx::ask`].
    #[doc(hidden)]
    pub fn asking(mut self, needs: &[String], offers: Vec<Offered>) -> Self {
        self.needs = needs.into();
        self.offers = offers.into();
        self
    }

    /// What another module offers, such as the teams: `ctx.ask(Roster)`. The
    /// module has declared that it needs it, or this is an error. It checks no
    /// permission: the route or tool that asks decides who sees what it got
    /// (ADR 0036 §4).
    pub async fn ask<O: Offer>(&self, _offer: O) -> Result<O::Answer, AskError> {
        if !self.needs.iter().any(|need| need == O::NAME) {
            return Err(AskError::NotNeeded(O::NAME));
        }
        let offered = self.offers.iter().find(|offered| offered.name() == O::NAME);
        let offered = offered.ok_or(AskError::NotOffered(O::NAME))?;
        offered.answer::<O>(self.db.clone()).await
    }

    /// Who is acting.
    pub fn actor(&self) -> &Actor {
        &self.actor
    }

    /// The database, on the pool skali manages for the whole program. A
    /// tile's tables are in the schema named after its id: `hello.greeting`.
    pub fn db(&self) -> &sqlx::PgPool {
        &self.db
    }

    /// skali's one timezone, the zone to tell "today" and local times by.
    /// It is `Europe/Stockholm` until an admin sets another, and is read
    /// when the context is made (ADR 0030).
    pub fn timezone(&self) -> Timezone {
        self.timezone.clone()
    }

    /// The language in force: the admin's choice, else the panel config's,
    /// else English. It is read when the context is made (ADR 0032).
    pub fn language(&self) -> Language {
        self.language
    }

    /// Whether the actor may do another of the tile's actions, named
    /// without the tile id (`write`), on `scope` when its rule is scoped.
    /// The permission of the route or command was checked before it ran.
    /// With `?` in a handler that returns `Result<_, Refused>`, a refusal
    /// becomes the usual 401, 403 or 404.
    pub async fn authorize(&self, action: &str, scope: Option<&Scope>) -> Result<(), Refused> {
        self.checks.authorize(action, scope).await
    }

    /// Puts an entry in skali's audit log: the `action`, named with the
    /// module's id first (`games.season.created`; any other name is
    /// refused), the `target` as a kind and an id, and the `details`.
    /// skali fills in who is acting and from which address. Neither the
    /// target nor the details may hold an email or a person's name; a
    /// user is named by id. The entry is written by this call, on its
    /// own: not inside a transaction of the module.
    pub async fn audit(
        &self,
        action: &str,
        target: Option<(&str, &str)>,
        details: serde_json::Value,
    ) -> Result<(), AuditError> {
        self.log.record(action, target, details).await
    }

    /// The display name of each of the users with these ids, for showing
    /// who did something. Ask for all of them at once: it is one query.
    /// Every id asked for is in the answer: one with no account, such as a
    /// deleted one, is not an error: its name is `a deleted account`, in the
    /// language in force ([`Ctx::language`]).
    /// This is how a tile gets a name; it never reads the platform's user
    /// tables itself. A tile stores the id only and asks when it shows it,
    /// so that nothing of a deleted account is left (ADR 0016). It checks no
    /// permission: who may see the names is decided by the route or command
    /// that shows them.
    pub async fn display_names(&self, ids: &[UserId]) -> Result<DisplayNames, sqlx::Error> {
        self.directory.display_names(ids, self.language).await
    }

    /// The users: `ctx.users().list(..)`, `ctx.users().holding(..)` and
    /// `ctx.users().register(..)`, all refused to MCP tools (ADR 0037 §4).
    pub fn users(&self) -> Users<'_> {
        Users {
            directory: self.directory.as_ref(),
        }
    }

    /// Outgoing mail: `ctx.mail().send(Mail { .. }).await`. Whether mail is
    /// set up is read with `ctx.mail().state().await`, which gives a
    /// [`MailState`](crate::MailState).
    pub fn mail(&self) -> Outgoing<'_> {
        Outgoing {
            mailer: self.mailer.as_ref(),
            directory: self.directory.as_ref(),
            actor: &self.actor,
            reply: false,
        }
    }

    /// The address of a page, for a link in a mail or another message that
    /// leaves skali: the public address joined with `route`, a route of the
    /// frontend such as the one of [`Tile::route`](crate::Tile::route). With
    /// no public address set it is the route alone (ADR 0034 §3).
    pub fn page_url(&self, route: &str) -> String {
        join(&self.public_url, route)
    }
}

/// `public_url` and `route` with one `/` between them.
fn join(public_url: &str, route: &str) -> String {
    if public_url.is_empty() {
        return route.to_string();
    }
    let base = public_url.trim_end_matches('/');
    format!("{base}/{}", route.trim_start_matches('/'))
}

impl<S: Send + Sync> FromRequestParts<S> for Ctx {
    type Rejection = StatusCode;

    /// skali puts the context on every request to a tile's route. A
    /// handler mounted any other way has none and answers 500.
    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, Self::Rejection> {
        parts
            .extensions
            .get::<Ctx>()
            .cloned()
            .ok_or(StatusCode::INTERNAL_SERVER_ERROR)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_url_has_one_slash_between_the_address_and_the_route() {
        let given = [
            ("https://club.example", "/notes"),
            ("https://club.example/", "/notes"),
            ("https://club.example", "notes"),
            ("", "/notes"),
        ]
        .map(|(public_url, route)| join(public_url, route));
        assert_eq!(
            given,
            [
                "https://club.example/notes",
                "https://club.example/notes",
                "https://club.example/notes",
                "/notes"
            ]
        );
    }
}
