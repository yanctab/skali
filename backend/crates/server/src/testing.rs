//! Support for testing a tile: its routes are called through the real
//! router, so the access check in a test is the one a deployment runs.
//! Tiles reach this through the `skali-testing` crate.

use std::sync::Arc;

use axum::body::Body;
use axum::http::{header, Request};
use chrono::Utc;
use skali_module_api::{Ctx, Mail, MailError, MailState, Module, Offer};
use sqlx::PgPool;
use tower::ServiceExt;

use crate::auth::access::Grant;
use crate::auth::{sessions, store, ScopedRole};
use crate::config::{Config, Environment};
use crate::http::{router, system_context, AppState};
use crate::language::Language;
use crate::mail::Outbox;
use crate::mcp_settings::{self, McpSettingsChange};
pub use crate::recording::{record_logs, Logs};
use crate::settings;
use crate::testdb::TestDb;
use crate::PanelLayout;

const PUBLIC_URL: &str = "https://skali.example.org";
const ADMIN: &str = "admin@club.example";

/// One tile running on a fresh database, which is dropped with the app.
/// The database is the Postgres at `SKALI_DATABASE_URL` (`just test`
/// sets it).
pub struct TestApp {
    state: AppState,
    outbox: Arc<Outbox>,
    module: String,
    _db: TestDb,
}

/// Who sends a request: made by [`TestApp::anonymous`], [`TestApp::user`]
/// or [`TestApp::admin`].
#[derive(Debug, Clone)]
pub struct Caller(Option<String>);

/// What a route answered.
#[derive(Debug, Clone, PartialEq)]
pub struct Answer {
    pub status: u16,
    /// The JSON body; null when there is none.
    pub body: serde_json::Value,
}

impl TestApp {
    /// Creates the database, applies the platform's and the tile's
    /// migrations and builds the router. Its panel lists all of the tile's
    /// tiles, without a section. Panics when the tile would not
    /// pass skali's start-up validation. What the tile needs of another module
    /// is not there, so asking for it fails; see [`TestApp::with_offer`].
    pub async fn new(module: Module) -> TestApp {
        TestApp::of(vec![module]).await
    }

    /// As [`TestApp::new`], with what `ctx.ask(offer)` gives: the test gives
    /// the answer itself, with no second module and none of its tables (ADR
    /// 0036 §6).
    ///
    /// ```ignore
    /// let app = TestApp::with_offer(crate::module(), Roster, vec![team]).await;
    /// ```
    pub async fn with_offer<O>(module: Module, offer: O, answer: O::Answer) -> TestApp
    where
        O: Offer,
        O::Answer: Clone + Sync,
    {
        // A stand-in for the offering module, with the offer and nothing else
        let owner = O::NAME.split('.').next().unwrap_or(O::NAME);
        let stand_in = Module::new(owner).offers(offer, move |_| {
            let answer = answer.clone();
            async move { Ok(answer) }
        });
        // The tile under test stays first
        TestApp::of(vec![module, stand_in]).await
    }

    /// What the tile under test answers when another module asks for `offer`.
    pub async fn offered<O: Offer>(&self, _offer: O) -> O::Answer {
        let offered = self.state.modules[0]
            .offers
            .iter()
            .find(|offered| offered.name() == O::NAME)
            .expect("the tile under test offers it");
        offered
            .answer::<O>(self.state.pool.clone())
            .await
            .expect("the tile answers")
    }

    async fn of(modules: Vec<Module>) -> TestApp {
        // A need is of the set of tiles of a build, not of the tile itself
        let mut alone = modules.clone();
        if alone.len() == 1 {
            alone[0].needs.clear();
        }
        let problems = crate::validate::validate(&alone);
        assert!(problems.is_empty(), "the tile is not valid: {problems:?}");
        let db = TestDb::new().await;
        crate::database::migrate_command(Some(&db.url()), &modules)
            .await
            .expect("the migrations apply");
        let pool = db.pool().await;
        store::record_tiles_seen(&pool, &modules)
            .await
            .expect("the tiles are recorded");
        let outbox = Arc::new(Outbox::default());
        TestApp {
            outbox: outbox.clone(),
            module: modules[0].id.clone(),
            state: AppState {
                layout: Arc::new(PanelLayout::of_all(&modules)),
                modules: Arc::new(modules),
                pool,
                config: Config {
                    public_url: PUBLIC_URL.to_string(),
                    environment: Environment::Development,
                    client_ip_header: None,
                },
                mailer: outbox,
                mail: Default::default(),
            },
            _db: db,
        }
    }

    /// The database, to prepare or inspect the tile's data.
    pub fn db(&self) -> &PgPool {
        &self.state.pool
    }

    /// The mails the tile's routes, commands and tick have sent, oldest
    /// first. Nothing was really sent: each address counts as a success.
    pub fn outbox(&self) -> Vec<Mail> {
        self.outbox.mails()
    }

    /// Sets the name `ctx.mail().sender()` reads beside its address; none
    /// until then.
    pub fn set_mail_sender_name(&self, name: &str) {
        self.outbox.set_sender_name(name);
    }

    /// The Reply-To each mail of [`TestApp::outbox`] asked for, in its order:
    /// none where the sender's address is answered.
    pub fn reply_tos(&self) -> Vec<Option<String>> {
        self.outbox.reply_tos()
    }

    /// Makes every mail fail with this from now on: each address gets the
    /// error, and nothing reaches the outbox.
    pub fn fail_mail(&self, error: MailError) {
        self.outbox.fail(error);
    }

    /// Sets what `ctx.mail().state()` reads; `Configured` until then. It
    /// changes nothing else: what is sent still gets to the outbox.
    pub fn set_mail_state(&self, state: MailState) {
        self.outbox.set_state(state);
    }

    /// A visitor who is not logged in.
    pub fn anonymous(&self) -> Caller {
        Caller(None)
    }

    /// A logged-in user with this email, created when new. The user has
    /// no group, role or tile until the test gives one.
    pub async fn user(&self, email: &str) -> Caller {
        let user = self.user_id(email).await;
        let id = sessions::create(&self.state.pool, user, false, None, None, Utc::now())
            .await
            .expect("a session is created");
        Caller(Some(format!("{}={id}", sessions::COOKIE)))
    }

    /// A logged-in administrator.
    pub async fn admin(&self) -> Caller {
        let user = self.user_id(ADMIN).await;
        store::set_admin(&self.state.pool, user)
            .await
            .expect("the admin flag is set");
        self.user(ADMIN).await
    }

    /// The id of the user with this email, created when new.
    pub async fn user_id(&self, email: &str) -> store::UserId {
        store::create_or_get_user(&self.state.pool, email, None)
            .await
            .expect("the user is created")
    }

    /// Registers a user with this name and no email, as an admin would, and
    /// gives the id.
    pub async fn register_user(&self, name: &str) -> store::UserId {
        let admin = self.user_id(ADMIN).await;
        crate::auth::admin::register(&self.state.pool, admin, name, None)
            .await
            .expect("the user is registered")
            .id
    }

    /// Deletes the user's account as an admin would, running the tile's
    /// `on_user_deleted`; says why when nothing was deleted.
    pub async fn delete_user(&self, user: store::UserId) -> Result<(), String> {
        let admin = self.user_id(ADMIN).await;
        let modules = &self.state.modules;
        match crate::auth::admin::delete_user(&self.state.pool, modules, admin, user, None).await {
            Ok(store::Erasure::Done) => Ok(()),
            Ok(store::Erasure::ModuleFailed(module)) => Err(format!("the module {module} failed")),
            Ok(refused) => Err(format!("{refused:?}")),
            Err(error) => Err(error.to_string()),
        }
    }

    /// Puts the user in a group, creating either when new.
    pub async fn join(&self, email: &str, group: &str) {
        let user = self.user_id(email).await;
        store::create_group(&self.state.pool, group, group)
            .await
            .expect("the group is created");
        store::add_member(&self.state.pool, group, user)
            .await
            .expect("the member is added");
    }

    /// Gives the user a role on one thing, such as `coach` of the `team`
    /// `u12-white`.
    pub async fn scoped_role(&self, email: &str, role: &str, scope_type: &str, scope_id: &str) {
        let user = self.user_id(email).await;
        let role = ScopedRole {
            role: role.to_string(),
            scope_type: scope_type.to_string(),
            scope_id: scope_id.to_string(),
        };
        store::assign_scoped_role(&self.state.pool, user, &role)
            .await
            .expect("the role is assigned");
    }

    /// Grants a tile to the members of a group, created when new.
    pub async fn grant_to_group(&self, tile: &str, group: &str) {
        store::create_group(&self.state.pool, group, group)
            .await
            .expect("the group is created");
        self.grant(tile, Grant::Group(group.to_string())).await;
    }

    /// Grants a tile to the one user with this email, created when new.
    pub async fn grant_to_user(&self, tile: &str, email: &str) {
        let user = self.user_id(email).await;
        self.grant(tile, Grant::User(user)).await;
    }

    /// Grants a tile to everyone who is logged in.
    pub async fn grant_to_logged_in(&self, tile: &str) {
        self.grant(tile, Grant::LoggedIn).await;
    }

    /// Grants a tile to anyone, logged in or not. Unlike the admin API
    /// this does not refuse a tile whose rule is not public; such a grant
    /// simply opens nothing.
    pub async fn grant_to_public(&self, tile: &str) {
        self.grant(tile, Grant::Public).await;
    }

    /// Turns a tile off, as an admin would.
    pub async fn turn_off(&self, tile: &str) {
        let known = store::set_tile_enabled(&self.state.pool, tile, false)
            .await
            .expect("the tile is changed");
        assert!(known, "the tile under test has no tile '{tile}'");
    }

    /// GET on a route of the tile; `path` is the path inside the tile.
    pub async fn get(&self, caller: &Caller, path: &str) -> Answer {
        self.request(caller, "GET", path, None).await
    }

    /// A request with a JSON body on a route of the tile, sent from the
    /// deployment's own origin.
    pub async fn send(
        &self,
        caller: &Caller,
        method: &str,
        path: &str,
        body: serde_json::Value,
    ) -> Answer {
        self.request(caller, method, path, Some(body)).await
    }

    /// A POST of a file's bytes to a route of the tile, as the browser sends
    /// a file, from the deployment's own origin.
    pub async fn post_file(&self, caller: &Caller, path: &str, bytes: Vec<u8>) -> Answer {
        let uri = format!("/api/modules/{}{path}", self.module);
        let body = Some(("application/octet-stream", bytes));
        self.call(caller, "POST", uri, body).await
    }

    /// Runs `skali <module-id> <args> --as <email>` as the program does,
    /// and gives what it would print, or why it failed.
    pub async fn command(&self, email: &str, args: &[&str]) -> Result<String, String> {
        let module = &self.state.modules[0];
        let program = crate::commands::subcommand(module)
            .ok_or_else(|| format!("the tile under test has no command: {}", module.id))?;
        let line = [&[module.id.as_str()], args, &["--as", email]].concat();
        let matches = program
            .try_get_matches_from(line)
            .map_err(|error| error.to_string())?;
        crate::commands::run(self.state.clone(), &self.module, email, &matches).await
    }

    /// Runs `skali mcp call <tool> --as <email>`, the one way to call a tool
    /// as a logged-in user while every caller of `/mcp` is anonymous: the
    /// result, or the words it is refused with.
    pub async fn tool_as(
        &self,
        email: &str,
        tool: &str,
        arguments: serde_json::Value,
    ) -> Result<serde_json::Value, String> {
        let arguments = arguments.to_string();
        let printed = crate::mcp::call(&self.state, Some(email), tool, &arguments).await?;
        serde_json::from_str(&printed).map_err(|error| error.to_string())
    }

    /// Runs the tile's tick as `skali tick` does, and gives why it failed
    /// when it did.
    pub async fn tick(&self) -> Result<(), String> {
        crate::tick::run(self.state.clone()).await
    }

    /// The context the tile's tick gets: its actor is the system. For a
    /// tile to call what its tick calls with a time of the test's choice.
    pub async fn system_context(&self) -> Ctx {
        system_context(self.state.clone(), self.module.clone())
            .await
            .expect("the context is made")
    }

    /// The panel as the caller sees it (`GET /api/panel`).
    pub async fn panel(&self, caller: &Caller) -> Answer {
        self.call(caller, "GET", "/api/panel".to_string(), None)
            .await
    }

    /// Turns MCP, and anonymous access over it, on or off, as an admin
    /// would.
    pub async fn mcp_settings(&self, enabled: bool, anonymous: bool) {
        let change = McpSettingsChange {
            enabled: Some(enabled),
            anonymous: Some(anonymous),
            ..McpSettingsChange::default()
        };
        let admin = self.user_id(ADMIN).await;
        mcp_settings::change(&self.state.pool, admin, &change, None)
            .await
            .expect("the MCP settings are stored");
    }

    /// Sets skali's timezone, as an admin would: `name` is a name from the
    /// tz database, such as `Pacific/Auckland`.
    pub async fn set_timezone(&self, name: &str) {
        let admin = self.user_id(ADMIN).await;
        settings::set_timezone(&self.state.pool, admin, name, None)
            .await
            .expect("the timezone is stored");
    }

    /// Sets skali's language, as an admin would: `code` is `en` or `sv`.
    /// It is English until then.
    pub async fn set_language(&self, code: &str) {
        let language = Language::from_code(code).expect("skali has the language");
        let admin = self.user_id(ADMIN).await;
        settings::set_language(&self.state.pool, admin, language, None)
            .await
            .expect("the language is stored");
    }

    /// A JSON-RPC request to `/mcp` as an MCP client sends it, such as
    /// `tools/list` or `tools/call`; the body of the answer is the whole
    /// JSON-RPC response. The caller is anonymous.
    pub async fn mcp(&self, method: &str, params: serde_json::Value) -> Answer {
        let body = serde_json::json!({
            "jsonrpc": "2.0", "id": 1, "method": method, "params": params
        });
        let request = Request::post("/mcp")
            // The public address's, without which /mcp refuses the request
            .header(header::HOST, "skali.example.org")
            .header(header::CONTENT_TYPE, "application/json")
            .header(header::ACCEPT, "application/json, text/event-stream")
            .body(Body::from(body.to_string()))
            .expect("the request is well formed");
        self.answer(request).await
    }

    async fn request(
        &self,
        caller: &Caller,
        method: &str,
        path: &str,
        body: Option<serde_json::Value>,
    ) -> Answer {
        let uri = format!("/api/modules/{}{path}", self.module);
        let body = body.map(|body| ("application/json", body.to_string().into_bytes()));
        self.call(caller, method, uri, body).await
    }

    async fn call(
        &self,
        caller: &Caller,
        method: &str,
        uri: String,
        body: Option<(&str, Vec<u8>)>,
    ) -> Answer {
        let mut request = Request::builder()
            .method(method)
            .uri(uri)
            .header(header::ORIGIN, PUBLIC_URL);
        if let Some(cookie) = &caller.0 {
            request = request.header(header::COOKIE, cookie);
        }
        let request = match body {
            Some((content_type, bytes)) => request
                .header(header::CONTENT_TYPE, content_type)
                .body(Body::from(bytes)),
            None => request.body(Body::empty()),
        }
        .expect("the request is well formed");
        self.answer(request).await
    }

    async fn answer(&self, request: Request<Body>) -> Answer {
        let response = router(self.state.clone())
            .oneshot(request)
            .await
            .expect("the router answers");
        let status = response.status().as_u16();
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .expect("the body is read");
        Answer {
            status,
            body: serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null),
        }
    }

    async fn grant(&self, tile: &str, grant: Grant) {
        let known = store::add_grant(&self.state.pool, tile, &grant)
            .await
            .expect("the grant is stored");
        assert!(known, "the tile under test has no tile '{tile}'");
    }
}

/// Runs an async test to its end on a runtime of its own, so a tile's
/// test is a plain `#[test]` and needs no runtime dependency:
///
/// ```ignore
/// #[test]
/// fn an_admin_reads_the_greeting() {
///     skali_testing::run(async {
///         let app = TestApp::new(module()).await;
///         let admin = app.admin().await;
///         assert_eq!(app.get(&admin, "/greeting").await.status, 200);
///     });
/// }
/// ```
pub fn run<F: std::future::Future>(test: F) -> F::Output {
    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("a runtime is built")
        .block_on(test)
}
