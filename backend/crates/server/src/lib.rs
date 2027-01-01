//! The skali program as a library.
//!
//! A build of skali is this library plus the tiles of one variant and its
//! panel config. The build generates a small `main` that hands them to [`run`]:
//!
//! ```ignore
//! fn main() -> std::process::ExitCode {
//!     skali_server::run(
//!         skali_server::Build {
//!             variant: "demo",
//!             panel: include_bytes!("panel.json"),
//!             panel_file: include_str!("panel.path"),
//!         },
//!         vec![tile_hello::module()],
//!     )
//! }
//! ```

mod auth;
mod commands;
mod config;
mod database;
mod describe;
#[cfg(test)]
mod fake_smtp;
mod http;
mod images;
mod invitation_mail;
mod language;
mod listing;
mod logging;
mod mail;
mod mail_command;
mod mail_settings;
mod mcp;
mod mcp_limit;
mod mcp_settings;
mod migrate;
mod panel_config;
#[cfg(any(test, feature = "testing"))]
mod recording;
mod secret_key;
mod settings;
#[cfg(any(test, feature = "testing"))]
mod testdb;
#[cfg(feature = "testing")]
pub mod testing;
mod theme;
mod tick;
mod validate;

use std::net::SocketAddr;
use std::process::ExitCode;

use clap::{CommandFactory, FromArgMatches, Parser, Subcommand};
use skali_module_api::Module;

use language::{Language, Source};
use settings::SetError;

pub use describe::describe;
pub use listing::list;
pub use migrate::{migrate, pending, MigrateError, Report};
pub use panel_config::{Header, PanelLayout, Section, TileEntry};
pub use validate::validate;

/// What the build knows about itself.
#[derive(Debug, Clone, Copy)]
pub struct Build {
    /// The variant this program was built from (`variants/<name>.json`).
    pub variant: &'static str,
    /// The panel config the build found, as it was at build time.
    pub panel: &'static [u8],
    /// Where the panel config was found; only to name it.
    pub panel_file: &'static str,
}

#[derive(Parser)]
#[command(
    name = "skali",
    version,
    about = "skali: a panel of tiles for small organizations"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Serve the API
    Serve {
        /// Address to listen on
        #[arg(long, env = "SKALI_ADDR", default_value = "127.0.0.1:8080")]
        addr: SocketAddr,
        /// The Postgres to use; it must be migrated already
        #[arg(long, env = "SKALI_DATABASE_URL")]
        database_url: Option<String>,
        /// The deployment's address, used to build links
        #[arg(long, env = "SKALI_PUBLIC_URL")]
        public_url: Option<String>,
        /// development or production
        #[arg(
            long,
            env = "SKALI_ENVIRONMENT",
            value_enum,
            default_value = "production"
        )]
        environment: config::Environment,
        /// Header carrying the client's address behind a proxy, e.g. X-Forwarded-For
        #[arg(long, env = "SKALI_CLIENT_IP_HEADER")]
        client_ip_header: Option<axum::http::HeaderName>,
        /// Email of the first admin, created at start when no admin exists
        #[arg(long, env = "SKALI_BOOTSTRAP_ADMIN_EMAIL")]
        bootstrap_admin_email: Option<String>,
    },
    /// Apply the pending migrations of the platform and of every tile
    Migrate {
        /// The Postgres to migrate
        #[arg(long, env = "SKALI_DATABASE_URL")]
        database_url: Option<String>,
    },
    /// Run what is due in every module, once, and end; meant to run daily
    Tick {
        /// The Postgres to use; it must be migrated already
        #[arg(long, env = "SKALI_DATABASE_URL")]
        database_url: Option<String>,
        /// The address users reach skali on, for the links of mails
        #[arg(long, env = "SKALI_PUBLIC_URL")]
        public_url: Option<String>,
    },
    /// Load example users with known passwords (development only)
    Seed {
        /// The Postgres to use; it must be migrated already
        #[arg(long, env = "SKALI_DATABASE_URL")]
        database_url: Option<String>,
        /// development or production; seeding is refused unless development
        #[arg(
            long,
            env = "SKALI_ENVIRONMENT",
            value_enum,
            default_value = "production"
        )]
        environment: config::Environment,
    },
    /// Manage the admins
    Admin {
        /// The admin acting, by email; the commands that act as an admin need it
        #[arg(long = "as", global = true)]
        acting: Option<String>,
        #[command(subcommand)]
        command: AdminCommand,
    },
    /// Read and change skali's general settings (needs --as)
    Settings {
        /// The admin acting, by email
        #[arg(long = "as", global = true)]
        acting: Option<String>,
        #[command(subcommand)]
        command: SettingsCommand,
    },
    /// Make the deployment's secret key, SKALI_SECRET_KEY
    SecretKey {
        #[command(subcommand)]
        command: SecretKeyCommand,
    },
    /// Check the mail settings (needs --as)
    Mail {
        /// The admin acting, by email
        #[arg(long = "as", global = true)]
        acting: Option<String>,
        #[command(subcommand)]
        command: MailCommand,
    },
    /// Try the MCP tools of the modules, as a user or an anonymous caller
    Mcp {
        /// The user calling, by email (default: an anonymous caller)
        #[arg(long = "as", global = true)]
        acting: Option<String>,
        /// The Postgres to use; it must be migrated already
        #[arg(long, env = "SKALI_DATABASE_URL", global = true)]
        database_url: Option<String>,
        #[command(subcommand)]
        command: McpCommand,
    },
    /// Name, on stderr, the tiles the panel config leaves out (for `just build`)
    #[command(hide = true)]
    PanelNote,
    /// Print what this build contains: variant, tiles, permissions, routes
    Describe {
        /// Machine-readable output
        #[arg(long)]
        json: bool,
    },
}

#[derive(Subcommand)]
enum SettingsCommand {
    /// Print skali's timezone, or set it when a name is given
    Timezone {
        /// A name in the tz database, e.g. Pacific/Auckland
        name: Option<String>,
        /// The Postgres to use; it must be migrated already
        #[arg(long, env = "SKALI_DATABASE_URL")]
        database_url: Option<String>,
    },
    /// Print the language in force and where it comes from, or choose it
    Language {
        /// en or sv
        name: Option<String>,
        /// The Postgres to use; it must be migrated already
        #[arg(long, env = "SKALI_DATABASE_URL")]
        database_url: Option<String>,
    },
    /// Print the mail settings in force, or store or remove the stored ones
    ///
    /// The deployment's settings, the SKALI_SMTP_* variables, are used as a
    /// whole when any of them is set; the stored ones are not used then.
    Mail {
        /// The Postgres to use; it must be migrated already
        #[arg(long, env = "SKALI_DATABASE_URL", global = true)]
        database_url: Option<String>,
        #[command(subcommand)]
        command: Option<MailSettingsCommand>,
    },
}

#[derive(Subcommand)]
enum MailSettingsCommand {
    /// Store the mail server's settings, all of them at once
    Set {
        /// The server's host name
        #[arg(long)]
        host: String,
        /// Its port (587 when left out)
        #[arg(long)]
        port: Option<u16>,
        /// none, starttls or tls (starttls when left out)
        #[arg(long)]
        tls: Option<String>,
        /// The user to sign in as; with a password and no user, the sender address
        #[arg(long)]
        user: Option<String>,
        /// Read that user's password from standard input
        #[arg(long)]
        password_stdin: bool,
        /// The address every mail is from
        #[arg(long)]
        from: String,
        /// The name shown with that address
        #[arg(long)]
        from_name: Option<String>,
        /// The server keeps the mail for someone to read, and delivers none
        #[arg(long)]
        test_inbox: bool,
    },
    /// Remove the stored settings
    Clear,
}

#[derive(Subcommand)]
enum SecretKeyCommand {
    /// Print a new random key: 32 bytes in base64
    New,
}

#[derive(Subcommand)]
enum MailCommand {
    /// Send a short test mail and print what happened
    ///
    /// The deployment's mail settings are read from these environment variables:
    ///
    ///   SKALI_SMTP_HOST       the server's host name
    ///   SKALI_SMTP_PORT       its port; 587 when unset
    ///   SKALI_SMTP_TLS        starttls (when unset), tls or none
    ///   SKALI_SMTP_USER       the user to sign in as, if the server asks for one
    ///   SKALI_SMTP_PASSWORD   that user's password
    ///   SKALI_SMTP_FROM       the address every mail is from
    ///   SKALI_SMTP_FROM_NAME  the name shown with it
    ///   SKALI_SMTP_TEST_INBOX true when the server delivers no mail
    ///
    /// With none of them set, the stored settings are used, which
    /// `skali settings mail` prints.
    #[command(verbatim_doc_comment)]
    Test {
        /// The address to send it to
        #[arg(long)]
        to: String,
        /// The Postgres to use; it must be migrated already
        #[arg(long, env = "SKALI_DATABASE_URL")]
        database_url: Option<String>,
    },
}

#[derive(Subcommand)]
enum McpCommand {
    /// Print the tools the caller may call, as JSON
    List,
    /// Run one tool and print its result, as JSON
    Call {
        /// The tool's name
        tool: String,
        /// The arguments, as JSON
        json: String,
    },
}

#[derive(Subcommand)]
enum AdminCommand {
    /// Create an admin (or reuse the account) and print its one-time setup link
    Create {
        /// The admin's email
        #[arg(long)]
        email: String,
        /// The admin's display name (default: the part of the email before @)
        #[arg(long)]
        name: Option<String>,
        /// The Postgres to use; it must be migrated already
        #[arg(long, env = "SKALI_DATABASE_URL")]
        database_url: Option<String>,
        /// The deployment's address, used to build the link
        #[arg(long, env = "SKALI_PUBLIC_URL")]
        public_url: Option<String>,
    },
    /// Print the audit log as JSON, newest first (needs --as)
    Audit {
        /// Only entries done by or tried against this email
        #[arg(long)]
        user: Option<String>,
        /// Only entries of this action, e.g. login.failed
        #[arg(long)]
        action: Option<String>,
        /// Only entries older than this id
        #[arg(long)]
        before: Option<i64>,
        /// The most entries to print
        #[arg(long, default_value_t = 50)]
        limit: i64,
        /// The Postgres to use; it must be migrated already
        #[arg(long, env = "SKALI_DATABASE_URL")]
        database_url: Option<String>,
    },
    /// Invite users and list them (needs --as)
    Users {
        /// The Postgres to use; it must be migrated already
        #[arg(long, env = "SKALI_DATABASE_URL", global = true)]
        database_url: Option<String>,
        /// The deployment's address, used to build links
        #[arg(long, env = "SKALI_PUBLIC_URL", global = true)]
        public_url: Option<String>,
        #[command(subcommand)]
        command: UsersCommand,
    },
    /// Manage groups and their members (needs --as)
    Groups {
        /// The Postgres to use; it must be migrated already
        #[arg(long, env = "SKALI_DATABASE_URL", global = true)]
        database_url: Option<String>,
        #[command(subcommand)]
        command: GroupsCommand,
    },
    /// List the scope types and roles of the build, and give users scoped roles (needs --as)
    Roles {
        /// The Postgres to use; it must be migrated already
        #[arg(long, env = "SKALI_DATABASE_URL", global = true)]
        database_url: Option<String>,
        #[command(subcommand)]
        command: RolesCommand,
    },
    /// List the tiles and grant them to groups, users or everyone (needs --as)
    Tiles {
        /// The Postgres to use; it must be migrated already
        #[arg(long, env = "SKALI_DATABASE_URL", global = true)]
        database_url: Option<String>,
        #[command(subcommand)]
        command: TilesCommand,
    },
}

#[derive(Subcommand)]
enum TilesCommand {
    /// Print every tile with its rule, state and grants
    List,
    /// Let a group, one user, all logged-in users, or the public use a tile
    Grant {
        /// The tile's id
        tile: String,
        /// Who: logged_in, or public (only for a tile whose rule is Public)
        #[arg(
            required_unless_present_any = ["group", "user", "id"],
            conflicts_with_all = ["group", "user", "id"]
        )]
        kind: Option<String>,
        /// Give the tile to the members of this group
        #[arg(long, conflicts_with = "user")]
        group: Option<String>,
        /// Give the tile to the user with this email
        #[arg(long)]
        user: Option<String>,
        /// Give the tile to the user with this id, as `users list` prints it
        #[arg(long, conflicts_with_all = ["group", "user"])]
        id: Option<i64>,
    },
    /// Turn a tile on; its data and grants were kept
    Enable {
        /// The tile's id
        tile: String,
    },
    /// Turn a tile off for everyone but admins; its data and grants stay
    Disable {
        /// The tile's id
        tile: String,
    },
    /// Take a grant away from a tile
    Revoke {
        /// The tile's id
        tile: String,
        /// Which grant: logged_in or public
        #[arg(
            required_unless_present_any = ["group", "user", "id"],
            conflicts_with_all = ["group", "user", "id"]
        )]
        kind: Option<String>,
        /// Take the tile away from this group
        #[arg(long, conflicts_with = "user")]
        group: Option<String>,
        /// Take the tile away from the user with this email
        #[arg(long)]
        user: Option<String>,
        /// Take the tile away from the user with this id
        #[arg(long, conflicts_with_all = ["group", "user"])]
        id: Option<i64>,
    },
}

#[derive(Subcommand)]
enum RolesCommand {
    /// Print the scope types and role names each module declares
    List,
    /// Give a user a role on one thing, e.g. coach of team u12-white
    Assign {
        #[command(flatten)]
        who: Who,
        #[arg(long)]
        role: String,
        #[arg(long)]
        scope_type: String,
        #[arg(long)]
        scope_id: String,
    },
    /// Take a scoped role from a user
    Remove {
        #[command(flatten)]
        who: Who,
        #[arg(long)]
        role: String,
        #[arg(long)]
        scope_type: String,
        #[arg(long)]
        scope_id: String,
    },
}

#[derive(Subcommand)]
enum GroupsCommand {
    /// Print the groups with their members
    List,
    /// Create a group
    Create {
        /// The group's name, a lowercase slug
        #[arg(long)]
        name: String,
        /// The group's title (default: the name)
        #[arg(long)]
        title: Option<String>,
    },
    /// Give a group a new name
    Rename {
        /// The group's name
        #[arg(long)]
        name: String,
        /// The new name
        #[arg(long)]
        to: String,
    },
    /// Remove a group and its memberships
    Remove {
        /// The group's name
        #[arg(long)]
        name: String,
    },
    /// Put a user in a group
    AddMember {
        /// The group's name
        #[arg(long)]
        name: String,
        #[command(flatten)]
        who: Who,
    },
    /// Take a user out of a group
    RemoveMember {
        /// The group's name
        #[arg(long)]
        name: String,
        #[command(flatten)]
        who: Who,
    },
}

#[derive(Subcommand)]
enum UsersCommand {
    /// Add a user and print the one-time invitation link
    Invite {
        /// The user's email
        #[arg(long)]
        email: String,
        /// The user's display name (default: the part of the email before @)
        #[arg(long)]
        name: Option<String>,
    },
    /// Add a user with a name and no email address: they cannot log in
    Register {
        /// The user's display name
        #[arg(long)]
        name: String,
    },
    /// Print the users with status, groups, scoped roles and last login
    List,
    /// Give a registered user an email address, which invites them, or
    /// correct that of an invited one
    SetAddress {
        /// The user's id, as `users list` prints it
        #[arg(long)]
        id: i64,
        /// The address
        #[arg(long)]
        email: String,
    },
    /// Make a one-time link for a user to set a new password
    PasswordLink {
        #[command(flatten)]
        who: Who,
    },
    /// Disable an account: it cannot log in and its sessions end
    Disable {
        #[command(flatten)]
        who: Who,
    },
    /// Enable a disabled account again
    Enable {
        #[command(flatten)]
        who: Who,
    },
    /// End every session of a user; the account stays active
    LogoutEverywhere {
        #[command(flatten)]
        who: Who,
    },
    /// Make a user an administrator
    MakeAdmin {
        #[command(flatten)]
        who: Who,
    },
    /// Take the administrator role from a user; refused for the last admin
    RevokeAdmin {
        #[command(flatten)]
        who: Who,
    },
    /// Delete an account: its name, email and logins are erased; cannot be undone
    Delete {
        #[command(flatten)]
        who: Who,
    },
}

/// The account a command is about: by its email, or by its id, which is the
/// way to one without an address.
#[derive(Debug, Clone, clap::Args)]
#[group(required = true, multiple = false)]
struct Who {
    /// The user's email
    #[arg(long)]
    email: Option<String>,
    /// The user's id, as `users list` prints it
    #[arg(long)]
    id: Option<i64>,
}

impl From<&str> for Who {
    fn from(email: &str) -> Self {
        Who {
            email: Some(email.to_string()),
            id: None,
        }
    }
}

impl std::fmt::Display for Who {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match (&self.email, self.id) {
            (Some(email), _) => f.write_str(email),
            (None, id) => write!(f, "user {}", id.unwrap_or_default()),
        }
    }
}

impl Who {
    fn not_an_account(&self) -> String {
        format!("{self} is not an account")
    }

    /// The id of the account. One given by id may not exist, which what is
    /// done with it then says.
    async fn find(&self, pool: &sqlx::PgPool) -> Result<auth::store::UserId, String> {
        if let Some(id) = self.id {
            return Ok(id);
        }
        let email = self.email.as_deref().unwrap_or_default();
        auth::store::find_user_id(pool, email)
            .await
            .map_err(|error| error.to_string())?
            .ok_or_else(|| self.not_an_account())
    }
}

/// The names skali's command line has, or will have: a module's commands
/// are mounted beside them, so no module may have one as its id.
pub(crate) fn platform_commands() -> Vec<String> {
    let own = Cli::command();
    own.get_subcommands()
        .map(|command| command.get_name().to_string())
        // clap adds `help` itself
        .chain(["help"].map(String::from))
        .collect()
}

/// Runs the skali program with the tiles of this build.
///
/// The set of tiles is checked first; a build with an invalid set does
/// not start.
pub fn run(build: Build, modules: Vec<Module>) -> ExitCode {
    logging::init();
    let variable = |name: &str| std::env::var(name).ok();
    run_from(std::env::args_os(), variable, build, modules)
}

/// What the deployment says about mail, or why it does not let skali start.
type ConfiguredMail = Result<mail_settings::Deployment, String>;

/// [`run`] on the given arguments, the first being the program's name, and
/// with the environment variables that are not arguments.
fn run_from<I, T>(
    args: I,
    variable: impl Fn(&str) -> Option<String>,
    build: Build,
    modules: Vec<Module>,
) -> ExitCode
where
    I: IntoIterator<Item = T>,
    T: Into<std::ffi::OsString> + Clone,
{
    // Checked before clap gets the modules: it panics on a name used twice
    let problems = validate(&modules);
    if !problems.is_empty() {
        for problem in &problems {
            tracing::error!(problem = %problem, "invalid tile set");
        }
        return ExitCode::from(2);
    }

    let tile_ids: Vec<&str> = modules
        .iter()
        .flat_map(|module| &module.tiles)
        .map(|tile| tile.id.as_str())
        .collect();
    let panel = match panel_config::parse(build.panel, &tile_ids) {
        Ok(panel) => panel,
        Err(problems) => {
            for problem in &problems {
                tracing::error!(file = %build.panel_file, problem = %problem, "invalid panel config");
            }
            return ExitCode::from(2);
        }
    };

    let program = Cli::command().subcommands(modules.iter().filter_map(commands::subcommand));
    let program = hide_env_values(program);
    let mail = mail_settings::Deployment::read(&variable);
    let matches = match program.try_get_matches_from(args) {
        Ok(matches) => matches,
        Err(error) => return print_usage(error),
    };
    if let Some((name, matches)) = matches.subcommand() {
        if modules.iter().any(|module| module.id == name) {
            return module_command(name, matches, modules, panel, mail);
        }
    }
    match Cli::from_arg_matches(&matches) {
        Ok(cli) => execute(cli, build, modules, panel, mail),
        Err(error) => print_usage(error),
    }
}

/// The variables whose value `--help` may show. Every other one is hidden,
/// so a new setting is not shown until it is listed here.
const SHOWN_IN_HELP: [&str; 4] = [
    "SKALI_ADDR",
    "SKALI_CLIENT_IP_HEADER",
    "SKALI_ENVIRONMENT",
    "SKALI_PUBLIC_URL",
];

/// `command` and its subcommands, those of the modules included, with no
/// value in `--help` but those of [`SHOWN_IN_HELP`].
fn hide_env_values(command: clap::Command) -> clap::Command {
    command
        .mut_args(|arg| {
            let shown = arg
                .get_env()
                .is_some_and(|variable| SHOWN_IN_HELP.iter().any(|name| variable == *name));
            arg.hide_env_values(!shown)
        })
        .mut_subcommands(hide_env_values)
}

/// Prints what clap has to say: `--help`, `--version` or a usage error.
fn print_usage(error: clap::Error) -> ExitCode {
    let _ = error.print();
    ExitCode::from(error.exit_code() as u8)
}

/// `skali <module-id> ...`: the command's text to stdout, or why not to stderr.
fn module_command(
    module: &str,
    matches: &clap::ArgMatches,
    modules: Vec<Module>,
    panel: PanelLayout,
    mailer: ConfiguredMail,
) -> ExitCode {
    let Some(acting) = matches.get_one::<String>("as") else {
        tracing::error!("this command needs --as <email>");
        return ExitCode::FAILURE;
    };
    let database_url = matches
        .get_one::<String>("database_url")
        .map(String::as_str);
    let result = block_on(async {
        let state = cli_state(database_url, modules, panel, mailer).await?;
        commands::run(state, module, acting, matches).await
    });
    print_result(result, &format!("the {module} command failed"))
}

/// The state a module's handler needs when the command line calls it.
async fn cli_state(
    database_url: Option<&str>,
    modules: Vec<Module>,
    panel: PanelLayout,
    mailer: ConfiguredMail,
) -> Result<http::AppState, String> {
    let deployment = mailer?;
    database::ensure_migrated(database_url, &modules).await?;
    let pool = database::pool(database_url).await?;
    let mailer = mail::in_force(pool.clone(), deployment.clone());
    // A command has no client; one that builds links, such as the tick, sets
    // its own address
    Ok(http::AppState {
        modules: std::sync::Arc::new(modules),
        layout: std::sync::Arc::new(panel),
        pool,
        config: config::Config {
            public_url: String::new(),
            environment: config::Environment::Production,
            client_ip_header: None,
        },
        mailer,
        mail: deployment,
    })
}

/// The text to stdout, or `failed` and why to the log.
fn print_result(result: Result<String, String>, failed: &str) -> ExitCode {
    match result {
        Ok(text) => {
            if !text.is_empty() {
                println!("{text}");
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            tracing::error!(%error, "{failed}");
            ExitCode::FAILURE
        }
    }
}

fn execute(
    cli: Cli,
    build: Build,
    modules: Vec<Module>,
    panel: PanelLayout,
    mailer: ConfiguredMail,
) -> ExitCode {
    match cli.command {
        Command::SecretKey {
            command: SecretKeyCommand::New,
        } => print_result(Ok(secret_key::new_base64()), "no key was made"),
        Command::PanelNote => {
            let unlisted: Vec<&str> = panel
                .unlisted(&modules)
                .map(|tile| tile.id.as_str())
                .collect();
            if !unlisted.is_empty() {
                eprintln!(
                    "note: not on the panel, as {} does not list them: {}",
                    build.panel_file,
                    unlisted.join(", ")
                );
            }
            ExitCode::SUCCESS
        }
        Command::Settings {
            acting,
            command: SettingsCommand::Timezone { name, database_url },
        } => {
            let Some(acting) = acting else {
                tracing::error!("this command needs --as <admin email>");
                return ExitCode::FAILURE;
            };
            let result = block_on(settings_timezone(
                database_url.as_deref(),
                &acting,
                name.as_deref(),
                &modules,
            ));
            print_result(result, "the settings command failed")
        }
        Command::Settings {
            acting,
            command: SettingsCommand::Language { name, database_url },
        } => {
            let Some(acting) = acting else {
                tracing::error!("this command needs --as <admin email>");
                return ExitCode::FAILURE;
            };
            let result = block_on(settings_language(
                database_url.as_deref(),
                &acting,
                name.as_deref(),
                &modules,
                &panel,
            ));
            print_result(result, "the settings command failed")
        }
        Command::Settings {
            acting,
            command:
                SettingsCommand::Mail {
                    database_url,
                    command,
                },
        } => {
            let Some(acting) = acting else {
                tracing::error!("this command needs --as <admin email>");
                return ExitCode::FAILURE;
            };
            let result = block_on(async {
                let url = database_url.as_deref();
                let input = &mut std::io::stdin().lock();
                settings_mail(url, &acting, command, input, mailer?, &modules).await
            });
            print_result(result, "the settings command failed")
        }
        Command::Mail {
            acting,
            command: MailCommand::Test { to, database_url },
        } => {
            let Some(acting) = acting else {
                tracing::error!("this command needs --as <admin email>");
                return ExitCode::FAILURE;
            };
            let result = block_on(async {
                let state = cli_state(database_url.as_deref(), modules, panel, mailer).await?;
                mail_command::test(&state, &acting, &to).await
            });
            print_result(result, "the mail test failed")
        }
        Command::Mcp {
            acting,
            database_url,
            command,
        } => {
            let result = block_on(async {
                let state = cli_state(database_url.as_deref(), modules, panel, mailer).await?;
                match command {
                    McpCommand::List => mcp::list(&state, acting.as_deref()).await,
                    McpCommand::Call { tool, json } => {
                        mcp::call(&state, acting.as_deref(), &tool, &json).await
                    }
                }
            });
            print_result(result, "the mcp command failed")
        }
        Command::Tick {
            database_url,
            public_url,
        } => {
            let result = block_on(async {
                // Before the database is checked, so that nothing migrates in between
                let lock = tick::lock(database_url.as_deref()).await?;
                let mut state = cli_state(database_url.as_deref(), modules, panel, mailer).await?;
                state.config.public_url = public_url.unwrap_or_default();
                let ran = tick::run(state).await.map(|()| String::new());
                // Held until here: closing the connection releases it
                drop(lock);
                ran
            });
            print_result(result, "the tick failed")
        }
        Command::Describe { json } => {
            let description = describe(build, &modules, panel);
            if json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&description).expect("description serializes")
                );
            } else {
                print!("{}", describe::as_text(&description));
            }
            ExitCode::SUCCESS
        }
        Command::Admin {
            command:
                AdminCommand::Audit {
                    user,
                    action,
                    before,
                    limit,
                    database_url,
                },
            acting,
        } => {
            let Some(acting) = acting else {
                tracing::error!("this command needs --as <admin email>");
                return ExitCode::FAILURE;
            };
            let filter = auth::audit::Filter {
                user,
                action,
                before,
                limit,
            };
            match block_on(admin_audit(
                database_url.as_deref(),
                &acting,
                filter,
                &modules,
            )) {
                Ok(json) => {
                    println!("{json}");
                    ExitCode::SUCCESS
                }
                Err(error) => {
                    tracing::error!(%error, "could not read the audit log");
                    ExitCode::FAILURE
                }
            }
        }
        Command::Admin {
            command:
                AdminCommand::Users {
                    database_url,
                    public_url,
                    command,
                },
            acting,
        } => {
            let Some(acting) = acting else {
                tracing::error!("this command needs --as <admin email>");
                return ExitCode::FAILURE;
            };
            let result = match command {
                UsersCommand::Invite { email, name } => block_on(admin_users_invite(
                    database_url.as_deref(),
                    public_url.as_deref(),
                    &acting,
                    &email,
                    name.as_deref(),
                    &modules,
                )),
                UsersCommand::Register { name } => block_on(admin_users_register(
                    database_url.as_deref(),
                    &acting,
                    &name,
                    &modules,
                )),
                UsersCommand::List => {
                    block_on(admin_users_list(database_url.as_deref(), &acting, &modules))
                }
                UsersCommand::SetAddress { id, email } => block_on(async {
                    let public_url = public_url.ok_or(
                        "SKALI_PUBLIC_URL is not set; it must be the address of the deployment",
                    )?;
                    // The mail is sent as the page sends it, which takes the
                    // state of the program
                    let mut state =
                        cli_state(database_url.as_deref(), modules, panel, mailer).await?;
                    state.config.public_url = public_url;
                    admin_users_set_address(&state, &acting, id, &email).await
                }),
                UsersCommand::PasswordLink { who } => block_on(admin_users_password_link(
                    database_url.as_deref(),
                    public_url.as_deref(),
                    &acting,
                    who,
                    &modules,
                )),
                UsersCommand::Disable { who } => block_on(admin_users_change(
                    database_url.as_deref(),
                    &acting,
                    who,
                    UserChange::Disable,
                    &modules,
                )),
                UsersCommand::Enable { who } => block_on(admin_users_change(
                    database_url.as_deref(),
                    &acting,
                    who,
                    UserChange::Enable,
                    &modules,
                )),
                UsersCommand::LogoutEverywhere { who } => block_on(admin_users_change(
                    database_url.as_deref(),
                    &acting,
                    who,
                    UserChange::LogoutEverywhere,
                    &modules,
                )),
                UsersCommand::MakeAdmin { who } => block_on(admin_users_change(
                    database_url.as_deref(),
                    &acting,
                    who,
                    UserChange::MakeAdmin,
                    &modules,
                )),
                UsersCommand::RevokeAdmin { who } => block_on(admin_users_change(
                    database_url.as_deref(),
                    &acting,
                    who,
                    UserChange::RevokeAdmin,
                    &modules,
                )),
                UsersCommand::Delete { who } => block_on(admin_users_delete(
                    database_url.as_deref(),
                    &acting,
                    who,
                    &modules,
                )),
            };
            match result {
                Ok(json) => {
                    println!("{json}");
                    ExitCode::SUCCESS
                }
                Err(error) => {
                    tracing::error!(%error, "the users command failed");
                    ExitCode::FAILURE
                }
            }
        }
        Command::Admin {
            command:
                AdminCommand::Groups {
                    database_url,
                    command,
                },
            acting,
        } => {
            let Some(acting) = acting else {
                tracing::error!("this command needs --as <admin email>");
                return ExitCode::FAILURE;
            };
            match block_on(admin_groups(
                database_url.as_deref(),
                &acting,
                command,
                &modules,
            )) {
                Ok(json) => {
                    println!("{json}");
                    ExitCode::SUCCESS
                }
                Err(error) => {
                    tracing::error!(%error, "the groups command failed");
                    ExitCode::FAILURE
                }
            }
        }
        Command::Admin {
            command:
                AdminCommand::Roles {
                    database_url,
                    command,
                },
            acting,
        } => {
            let Some(acting) = acting else {
                tracing::error!("this command needs --as <admin email>");
                return ExitCode::FAILURE;
            };
            match block_on(admin_roles(
                database_url.as_deref(),
                &acting,
                command,
                &modules,
            )) {
                Ok(json) => {
                    println!("{json}");
                    ExitCode::SUCCESS
                }
                Err(error) => {
                    tracing::error!(%error, "the roles command failed");
                    ExitCode::FAILURE
                }
            }
        }
        Command::Admin {
            command:
                AdminCommand::Tiles {
                    database_url,
                    command,
                },
            acting,
        } => {
            let Some(acting) = acting else {
                tracing::error!("this command needs --as <admin email>");
                return ExitCode::FAILURE;
            };
            match block_on(admin_tiles(
                database_url.as_deref(),
                &acting,
                command,
                &modules,
                &panel,
            )) {
                Ok(json) => {
                    println!("{json}");
                    ExitCode::SUCCESS
                }
                Err(error) => {
                    tracing::error!(%error, "the tiles command failed");
                    ExitCode::FAILURE
                }
            }
        }
        Command::Admin {
            acting: _,
            command:
                AdminCommand::Create {
                    email,
                    name,
                    database_url,
                    public_url,
                },
        } => match block_on(admin_create(
            database_url.as_deref(),
            public_url.as_deref(),
            &email,
            name.as_deref(),
            &modules,
        )) {
            Ok(link) => {
                println!("{link}");
                ExitCode::SUCCESS
            }
            Err(error) => {
                tracing::error!(%error, "could not create the admin");
                ExitCode::FAILURE
            }
        },
        Command::Seed {
            database_url,
            environment,
        } => {
            if environment != config::Environment::Development {
                tracing::error!("seeding is refused in production: known passwords must never reach a deployment");
                return ExitCode::FAILURE;
            }
            match block_on(seed_command(database_url.as_deref(), &modules)) {
                Ok(()) => ExitCode::SUCCESS,
                Err(error) => {
                    tracing::error!(%error, "could not seed");
                    ExitCode::FAILURE
                }
            }
        }
        Command::Migrate { database_url } => {
            match block_on(database::migrate_command(database_url.as_deref(), &modules)) {
                Ok(()) => ExitCode::SUCCESS,
                Err(error) => {
                    tracing::error!(%error, "could not migrate");
                    ExitCode::FAILURE
                }
            }
        }
        Command::Serve {
            addr,
            database_url,
            public_url,
            environment,
            client_ip_header,
            bootstrap_admin_email,
        } => match serve(
            addr,
            database_url,
            public_url,
            environment,
            client_ip_header,
            bootstrap_admin_email,
            modules,
            panel,
            mailer,
        ) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                tracing::error!(%error, %addr, "could not serve");
                ExitCode::FAILURE
            }
        },
    }
}

/// `skali seed`: loads the example users and says what it did.
async fn seed_command(database_url: Option<&str>, modules: &[Module]) -> Result<(), String> {
    database::ensure_migrated(database_url, modules).await?;
    let pool = database::pool(database_url).await?;
    let seeded = auth::seed::seed(&pool, modules)
        .await
        .map_err(|error| error.to_string())?;
    for (email, password) in &seeded.accounts {
        println!("{email} {password}");
    }
    if !seeded.coach_scoped {
        println!(
            "no module in this build declares the team scope type: the coach has no scoped role"
        );
    }
    Ok(())
}

async fn admin_create(
    database_url: Option<&str>,
    public_url: Option<&str>,
    email: &str,
    name: Option<&str>,
    modules: &[Module],
) -> Result<String, String> {
    let public_url = public_url
        .ok_or("SKALI_PUBLIC_URL is not set; it must be the address of the deployment")?;
    database::ensure_migrated(database_url, modules).await?;
    let pool = database::pool(database_url).await?;
    auth::admin::create(&pool, email, name, public_url, chrono::Utc::now())
        .await
        .map_err(|error| error.to_string())
}

/// The account of `acting`, when it passes the access decision for admin
/// routes: the same one the HTTP API makes.
async fn require_admin(pool: &sqlx::PgPool, acting: &str) -> Result<auth::UserPrincipal, String> {
    let principal = match auth::store::find_user_id(pool, acting)
        .await
        .map_err(|error| error.to_string())?
    {
        Some(user) => auth::store::load_principal(pool, user)
            .await
            .map_err(|error| error.to_string())?
            .map_or(auth::Principal::Anonymous, auth::Principal::User),
        None => auth::Principal::Anonymous,
    };
    auth::extractor::authorize(&principal, http::RouteRule::Admin)
        .map_err(|_| format!("{acting} is not an admin"))?;
    match principal {
        auth::Principal::User(user) => Ok(user),
        auth::Principal::Anonymous => Err(format!("{acting} is not an admin")),
    }
}

/// `skali settings timezone [<name>] --as <email>`: the zone that applies,
/// after setting it when a name is given.
async fn settings_timezone(
    database_url: Option<&str>,
    acting: &str,
    name: Option<&str>,
    modules: &[Module],
) -> Result<String, String> {
    database::ensure_migrated(database_url, modules).await?;
    let pool = database::pool(database_url).await?;
    let admin = require_admin(&pool, acting).await?;
    if let Some(name) = name {
        settings::set_timezone(&pool, admin.id, name, None)
            .await
            .map_err(|error| match error {
                SetError::TimezoneUnknown => {
                    format!("there is no timezone {name} in the tz database")
                }
                SetError::Database(error) => error.to_string(),
            })?;
    }
    settings::timezone(&pool)
        .await
        .map_err(|error| error.to_string())
}

/// `skali settings language [<name>] --as <email>`: the language in force and
/// where it comes from, after choosing it when a name is given.
async fn settings_language(
    database_url: Option<&str>,
    acting: &str,
    name: Option<&str>,
    modules: &[Module],
    layout: &PanelLayout,
) -> Result<String, String> {
    database::ensure_migrated(database_url, modules).await?;
    let pool = database::pool(database_url).await?;
    let admin = require_admin(&pool, acting).await?;
    if let Some(name) = name {
        let language = Language::from_code(name)
            .ok_or_else(|| format!("there is no language {name}; choose en or sv"))?;
        settings::set_language(&pool, admin.id, language, None)
            .await
            .map_err(|error| error.to_string())?;
    }
    let (language, source) = language::with_source(&pool, layout)
        .await
        .map_err(|error| error.to_string())?;
    let source = match source {
        Source::Admin => "chosen by an admin",
        Source::PanelConfig => "from the panel config",
        Source::Default => "the default",
    };
    Ok(format!("{} ({source})", language.code()))
}

/// `skali settings mail [set ...] --as <email>`: the mail settings in force,
/// as JSON, after the change when one is asked for.
async fn settings_mail(
    database_url: Option<&str>,
    acting: &str,
    command: Option<MailSettingsCommand>,
    input: &mut dyn std::io::Read,
    deployment: mail_settings::Deployment,
    modules: &[Module],
) -> Result<String, String> {
    database::ensure_migrated(database_url, modules).await?;
    let pool = database::pool(database_url).await?;
    let admin = require_admin(&pool, acting).await?;
    let deployment = &deployment;
    let changed = match command {
        None => Ok(()),
        Some(MailSettingsCommand::Clear) => {
            mail_settings::clear(&pool, deployment, admin.id, None).await
        }
        Some(MailSettingsCommand::Set {
            host,
            port,
            tls,
            user,
            password_stdin,
            from,
            from_name,
            test_inbox,
        }) => {
            let password = password_stdin.then(|| read_password(input)).transpose()?;
            let change = mail_settings::MailChange {
                host,
                port,
                tls,
                user,
                password,
                from,
                from_name,
                test_inbox,
            };
            mail_settings::set(&pool, deployment, admin.id, &change, None).await
        }
    };
    changed.map_err(|error| error.to_string())?;
    mail_settings::show(&pool, deployment)
        .await
        .map_err(|error| error.to_string())
}

/// The password on standard input, without the newline that ends it.
fn read_password(input: &mut dyn std::io::Read) -> Result<String, String> {
    let mut text = String::new();
    input
        .read_to_string(&mut text)
        .map_err(|error| format!("the password could not be read: {error}"))?;
    let password = text.strip_suffix('\n').unwrap_or(&text);
    let password = password.strip_suffix('\r').unwrap_or(password);
    if password.is_empty() {
        return Err("--password-stdin read no password".to_string());
    }
    Ok(password.to_string())
}

/// `skali admin users invite --as <email>`: the new user and the link, as JSON.
async fn admin_users_invite(
    database_url: Option<&str>,
    public_url: Option<&str>,
    acting: &str,
    email: &str,
    name: Option<&str>,
    modules: &[Module],
) -> Result<String, String> {
    let public_url = public_url
        .ok_or("SKALI_PUBLIC_URL is not set; it must be the address of the deployment")?;
    database::ensure_migrated(database_url, modules).await?;
    let pool = database::pool(database_url).await?;
    let admin = require_admin(&pool, acting).await?;
    let invitation = auth::admin::invite(
        &pool,
        admin.id,
        email,
        name,
        public_url,
        None,
        chrono::Utc::now(),
    )
    .await
    .map_err(|error| match error {
        auth::admin::InviteError::EmailTaken => format!("{email} is already an account"),
        auth::admin::InviteError::Database(error) => error.to_string(),
    })?;
    serde_json::to_string_pretty(
        &serde_json::json!({ "user": invitation.user, "link": invitation.link }),
    )
    .map_err(|error| error.to_string())
}

/// `skali admin users password-link --as <email>`: the link, as JSON.
async fn admin_users_password_link(
    database_url: Option<&str>,
    public_url: Option<&str>,
    acting: &str,
    who: impl Into<Who>,
    modules: &[Module],
) -> Result<String, String> {
    let public_url = public_url
        .ok_or("SKALI_PUBLIC_URL is not set; it must be the address of the deployment")?;
    database::ensure_migrated(database_url, modules).await?;
    let pool = database::pool(database_url).await?;
    let admin = require_admin(&pool, acting).await?;
    let who = who.into();
    let user = who.find(&pool).await?;
    let link =
        auth::admin::password_link(&pool, admin.id, user, public_url, None, chrono::Utc::now())
            .await
            .map_err(|error| error.to_string())?;
    let link = match link {
        auth::admin::PasswordLink::Issued(link) => link,
        auth::admin::PasswordLink::NotFound => return Err(who.not_an_account()),
        auth::admin::PasswordLink::Registered => return Err(REGISTERED.to_string()),
    };
    serde_json::to_string_pretty(&serde_json::json!({ "link": link }))
        .map_err(|error| error.to_string())
}

const LAST_ADMIN: &str = "refused: that is the only active admin";
const OWN_ACCOUNT: &str = "refused: an admin cannot delete their own account";
const REGISTERED: &str = "refused: that user is registered, without an email address";

/// What `skali admin users disable|enable|logout-everywhere|make-admin|revoke-admin` does to a user.
#[derive(Clone, Copy)]
enum UserChange {
    Disable,
    Enable,
    LogoutEverywhere,
    MakeAdmin,
    RevokeAdmin,
}

/// `skali admin users disable|enable|logout-everywhere|make-admin|revoke-admin --as <email>`:
/// the same actions as the admin routes, audited the same way.
async fn admin_users_change(
    database_url: Option<&str>,
    acting: &str,
    who: impl Into<Who>,
    change: UserChange,
    modules: &[Module],
) -> Result<String, String> {
    database::ensure_migrated(database_url, modules).await?;
    let pool = database::pool(database_url).await?;
    let admin = require_admin(&pool, acting).await?;
    let who = who.into();
    let user = who.find(&pool).await?;
    let now = chrono::Utc::now();
    let outcome = match change {
        UserChange::Disable => {
            auth::admin::set_status(
                &pool,
                admin.id,
                user,
                auth::store::Status::Disabled,
                None,
                now,
            )
            .await
        }
        UserChange::Enable => {
            auth::admin::set_status(
                &pool,
                admin.id,
                user,
                auth::store::Status::Active,
                None,
                now,
            )
            .await
        }
        UserChange::MakeAdmin => auth::admin::set_admin(&pool, admin.id, user, true, None).await,
        UserChange::RevokeAdmin => auth::admin::set_admin(&pool, admin.id, user, false, None).await,
        UserChange::LogoutEverywhere => {
            auth::admin::logout_everywhere(&pool, admin.id, user, None, now)
                .await
                .map(|found| {
                    if found {
                        auth::store::Change::Done
                    } else {
                        auth::store::Change::NotFound
                    }
                })
        }
    }
    .map_err(|error| error.to_string())?;
    match outcome {
        auth::store::Change::Done => {}
        auth::store::Change::NotFound => return Err(who.not_an_account()),
        auth::store::Change::LastAdmin => return Err(LAST_ADMIN.to_string()),
        auth::store::Change::Registered => return Err(REGISTERED.to_string()),
    }
    Ok(serde_json::json!({ "ok": true }).to_string())
}

/// `skali admin users delete --as <email>`: the same action as the admin
/// route, audited the same way.
async fn admin_users_delete(
    database_url: Option<&str>,
    acting: &str,
    who: impl Into<Who>,
    modules: &[Module],
) -> Result<String, String> {
    database::ensure_migrated(database_url, modules).await?;
    let pool = database::pool(database_url).await?;
    let admin = require_admin(&pool, acting).await?;
    let who = who.into();
    let user = who.find(&pool).await?;
    let erasure = auth::admin::delete_user(&pool, modules, admin.id, user, None)
        .await
        .map_err(|error| error.to_string())?;
    match erasure {
        auth::store::Erasure::Done => Ok(serde_json::json!({ "ok": true }).to_string()),
        auth::store::Erasure::NotFound => Err(who.not_an_account()),
        auth::store::Erasure::LastAdmin => Err(LAST_ADMIN.to_string()),
        auth::store::Erasure::OwnAccount => Err(OWN_ACCOUNT.to_string()),
        auth::store::Erasure::ModuleFailed(module) => Err(format!(
            "nothing was deleted: the module {module} failed to remove what it holds about the user"
        )),
    }
}

/// `skali admin users register --name <name> --as <email>`: the new user, as
/// JSON.
async fn admin_users_register(
    database_url: Option<&str>,
    acting: &str,
    name: &str,
    modules: &[Module],
) -> Result<String, String> {
    database::ensure_migrated(database_url, modules).await?;
    let pool = database::pool(database_url).await?;
    let admin = require_admin(&pool, acting).await?;
    let user = auth::admin::register(&pool, admin.id, name, None)
        .await
        .map_err(|error| match error {
            auth::admin::RegisterError::NameRequired => "--name is blank".to_string(),
            auth::admin::RegisterError::Database(error) => error.to_string(),
        })?;
    serde_json::to_string_pretty(&serde_json::json!({ "user": user }))
        .map_err(|error| error.to_string())
}

/// `skali admin users set-address --id <id> --email <email> --as <email>`: the
/// same action as the Users page, with the user, the link and what became of
/// the mail as JSON.
async fn admin_users_set_address(
    state: &http::AppState,
    acting: &str,
    user: auth::store::UserId,
    email: &str,
) -> Result<String, String> {
    use auth::admin::AddressError;
    use auth::store::AddressError as Refused;
    let admin = require_admin(&state.pool, acting).await?;
    let invitation = auth::admin::set_address(
        &state.pool,
        admin.id,
        user,
        email,
        &state.config.public_url,
        None,
        chrono::Utc::now(),
    )
    .await
    .map_err(|error| match error {
        AddressError::Invalid => "--email is not a well formed address".to_string(),
        AddressError::Store(Refused::NotFound) => format!("user {user} is not an account"),
        AddressError::Store(Refused::Fixed) => {
            "refused: only a registered or invited user's address can be changed".to_string()
        }
        AddressError::Store(Refused::Taken) => format!("{email} is already an account"),
        AddressError::Store(Refused::Database(error)) => error.to_string(),
        // Both are about taking an address away, which this does not do
        AddressError::Store(other @ (Refused::Registered | Refused::AdminNeedsAddress)) => {
            format!("{other:?}")
        }
    })?;
    let user = invitation.user;
    let to = user.email.as_deref().unwrap_or_default();
    let mail = invitation_mail::send(state, to, &user.display_name, &invitation.link).await;
    serde_json::to_string_pretty(
        &serde_json::json!({ "user": user, "link": invitation.link, "mail": mail }),
    )
    .map_err(|error| error.to_string())
}

/// `skali admin users list --as <email>`: the users as JSON.
async fn admin_users_list(
    database_url: Option<&str>,
    acting: &str,
    modules: &[Module],
) -> Result<String, String> {
    database::ensure_migrated(database_url, modules).await?;
    let pool = database::pool(database_url).await?;
    require_admin(&pool, acting).await?;
    let users = auth::store::list_users(&pool)
        .await
        .map_err(|error| error.to_string())?;
    serde_json::to_string_pretty(&serde_json::json!({ "users": users }))
        .map_err(|error| error.to_string())
}

fn group_error(error: auth::admin::GroupError) -> String {
    use auth::admin::GroupError;
    match error {
        GroupError::InvalidName => "the name must be a lowercase slug".to_string(),
        GroupError::Reserved => "the name admin is reserved".to_string(),
        GroupError::NameTaken => "there is already a group with that name".to_string(),
        GroupError::NotFound => "there is no such group or user".to_string(),
        GroupError::Database(error) => error,
    }
}

/// `skali admin groups ... --as <email>`: the same actions as the group
/// routes, audited the same way; the result as JSON.
async fn admin_groups(
    database_url: Option<&str>,
    acting: &str,
    command: GroupsCommand,
    modules: &[Module],
) -> Result<String, String> {
    database::ensure_migrated(database_url, modules).await?;
    let pool = database::pool(database_url).await?;
    let admin = require_admin(&pool, acting).await?;
    match command {
        GroupsCommand::List => {
            let groups = auth::store::list_groups(&pool, modules)
                .await
                .map_err(|error| error.to_string())?;
            return serde_json::to_string_pretty(&serde_json::json!({ "groups": groups }))
                .map_err(|error| error.to_string());
        }
        GroupsCommand::Create { name, title } => {
            auth::admin::create_group(&pool, admin.id, &name, title.as_deref(), None).await
        }
        GroupsCommand::Rename { name, to } => {
            auth::admin::rename_group(&pool, admin.id, &name, &to, None).await
        }
        GroupsCommand::Remove { name } => {
            auth::admin::remove_group(&pool, admin.id, &name, None).await
        }
        GroupsCommand::AddMember { name, who } => {
            let user = who.find(&pool).await?;
            auth::admin::add_member(&pool, admin.id, &name, user, None).await
        }
        GroupsCommand::RemoveMember { name, who } => {
            let user = who.find(&pool).await?;
            auth::admin::remove_member(&pool, admin.id, &name, user, None).await
        }
    }
    .map_err(group_error)?;
    Ok(serde_json::json!({ "ok": true }).to_string())
}

/// `skali admin roles ... --as <email>`: the same actions as the roles
/// routes, audited the same way; the result as JSON.
async fn admin_roles(
    database_url: Option<&str>,
    acting: &str,
    command: RolesCommand,
    modules: &[Module],
) -> Result<String, String> {
    use auth::admin::ScopedRoleError;
    database::ensure_migrated(database_url, modules).await?;
    let pool = database::pool(database_url).await?;
    let admin = require_admin(&pool, acting).await?;
    let (who, role, assign) = match command {
        RolesCommand::List => {
            return serde_json::to_string_pretty(
                &serde_json::json!({ "modules": auth::admin::declared_roles(modules) }),
            )
            .map_err(|error| error.to_string());
        }
        RolesCommand::Assign {
            who,
            role,
            scope_type,
            scope_id,
        } => (
            who,
            auth::ScopedRole {
                role,
                scope_type,
                scope_id,
            },
            true,
        ),
        RolesCommand::Remove {
            who,
            role,
            scope_type,
            scope_id,
        } => (
            who,
            auth::ScopedRole {
                role,
                scope_type,
                scope_id,
            },
            false,
        ),
    };
    let user = who.find(&pool).await?;
    if assign {
        auth::admin::assign_scoped_role(&pool, modules, admin.id, user, &role, None).await
    } else {
        auth::admin::remove_scoped_role(&pool, admin.id, user, &role, None).await
    }
    .map_err(|error| match error {
        ScopedRoleError::NotFound => "there is no such user or role".to_string(),
        ScopedRoleError::UnknownRole => "no module of the build declares that role".to_string(),
        ScopedRoleError::UnknownScopeType => {
            "no module of the build declares that scope type".to_string()
        }
        ScopedRoleError::Database(error) => error.to_string(),
    })?;
    Ok(serde_json::json!({ "ok": true }).to_string())
}

fn tile_grant_error(error: auth::admin::TileGrantError) -> String {
    use auth::admin::TileGrantError;
    match error {
        TileGrantError::NotFound => "there is no such tile or grant".to_string(),
        TileGrantError::TileNotPublic => {
            "only a tile whose rule is Public can be granted to the public".to_string()
        }
        TileGrantError::Database(error) => error.to_string(),
    }
}

/// The grant the arguments name; clap lets exactly one of them through.
/// An unknown tile is left for what is done with the grant to say.
async fn grant_of(
    pool: &sqlx::PgPool,
    tile_known: bool,
    kind: Option<String>,
    group: Option<String>,
    user: Option<String>,
    id: Option<i64>,
) -> Result<auth::access::Grant, String> {
    if let Some(id) = id {
        let account = auth::store::user_exists(pool, id)
            .await
            .map_err(|error| error.to_string())?;
        if tile_known && !account {
            return Err("there is no such user".to_string());
        }
        return Ok(auth::access::Grant::User(id));
    }
    if let Some(email) = user {
        let id = auth::store::find_user_id(pool, &email)
            .await
            .map_err(|error| error.to_string())?
            .ok_or_else(|| format!("there is no user {email}"))?;
        return Ok(auth::access::Grant::User(id));
    }
    match (kind.as_deref(), group) {
        (_, Some(group)) => Ok(auth::access::Grant::Group(group)),
        (Some("logged_in"), None) => Ok(auth::access::Grant::LoggedIn),
        (Some("public"), None) => Ok(auth::access::Grant::Public),
        (other, None) => {
            let other = other.unwrap_or_default();
            Err(format!("{other} is not a grant: use logged_in or public"))
        }
    }
}

/// `skali admin tiles ... --as <email>`: the same actions as the tile
/// routes, audited the same way; the result as JSON.
async fn admin_tiles(
    database_url: Option<&str>,
    acting: &str,
    command: TilesCommand,
    modules: &[Module],
    layout: &PanelLayout,
) -> Result<String, String> {
    database::ensure_migrated(database_url, modules).await?;
    let pool = database::pool(database_url).await?;
    let admin = require_admin(&pool, acting).await?;
    auth::store::record_tiles_seen(&pool, modules)
        .await
        .map_err(|error| error.to_string())?;
    let known = |id: &str| modules.iter().flat_map(|m| &m.tiles).any(|t| t.id == id);
    match command {
        TilesCommand::List => {
            let tiles = auth::admin::list_tiles(&pool, modules, layout, None)
                .await
                .map_err(|error| error.to_string())?;
            return serde_json::to_string_pretty(&serde_json::json!({ "tiles": tiles }))
                .map_err(|error| error.to_string());
        }
        TilesCommand::Grant {
            tile,
            kind,
            group,
            user,
            id,
        } => {
            let grant = grant_of(&pool, known(&tile), kind, group, user, id).await?;
            auth::admin::grant_tile(&pool, modules, admin.id, &tile, &grant, None).await
        }
        TilesCommand::Enable { tile } => {
            auth::admin::change_tile(&pool, modules, admin.id, &tile, true, None).await
        }
        TilesCommand::Disable { tile } => {
            auth::admin::change_tile(&pool, modules, admin.id, &tile, false, None).await
        }
        TilesCommand::Revoke {
            tile,
            kind,
            group,
            user,
            id,
        } => {
            let grant = grant_of(&pool, known(&tile), kind, group, user, id).await?;
            auth::admin::revoke_tile(&pool, admin.id, &tile, &grant, None).await
        }
    }
    .map_err(tile_grant_error)?;
    Ok(serde_json::json!({ "ok": true }).to_string())
}

/// `skali admin audit --as <email>`: the audit log as JSON, for an admin.
async fn admin_audit(
    database_url: Option<&str>,
    acting: &str,
    filter: auth::audit::Filter,
    modules: &[Module],
) -> Result<String, String> {
    database::ensure_migrated(database_url, modules).await?;
    let pool = database::pool(database_url).await?;
    require_admin(&pool, acting).await?;
    let entries = auth::audit::list(&pool, &filter)
        .await
        .map_err(|error| error.to_string())?;
    serde_json::to_string_pretty(&serde_json::json!({ "entries": entries }))
        .map_err(|error| error.to_string())
}

fn block_on<T>(future: impl std::future::Future<Output = T>) -> T {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("a tokio runtime")
        .block_on(future)
}

/// Everything start-up does before listening: migrate, record the
/// tiles, and bootstrap the first admin. Returns the pool and the setup
/// link of a newly bootstrapped admin.
async fn prepare(
    database_url: Option<String>,
    modules: &[Module],
    public_url: &str,
    bootstrap_admin_email: Option<String>,
) -> Result<(sqlx::PgPool, Option<String>), Box<dyn std::error::Error>> {
    database::ensure_migrated(database_url.as_deref(), modules).await?;
    let pool = database::pool(database_url.as_deref()).await?;
    auth::store::record_tiles_seen(&pool, modules).await?;
    let link = match bootstrap_admin_email {
        Some(email) => {
            auth::admin::bootstrap(&pool, &email, public_url, chrono::Utc::now()).await?
        }
        None => None,
    };
    Ok((pool, link))
}

// The settings of `skali serve` and what the build holds
#[allow(clippy::too_many_arguments)]
fn serve(
    addr: SocketAddr,
    database_url: Option<String>,
    public_url: Option<String>,
    environment: config::Environment,
    client_ip_header: Option<axum::http::HeaderName>,
    bootstrap_admin_email: Option<String>,
    modules: Vec<Module>,
    panel: PanelLayout,
    mailer: ConfiguredMail,
) -> Result<(), Box<dyn std::error::Error>> {
    let public_url = public_url
        .ok_or("SKALI_PUBLIC_URL is not set; it must be the address of the deployment")?;
    let deployment = mailer?;
    let config = config::Config {
        public_url,
        environment,
        client_ip_header,
    };
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    runtime.block_on(async move {
        let (pool, link) = prepare(
            database_url,
            &modules,
            &config.public_url,
            bootstrap_admin_email,
        )
        .await?;
        if let Some(link) = link {
            tracing::warn!(link = %link, "first admin setup link");
        }
        let mailer = mail::in_force(pool.clone(), deployment.clone());
        // Listened for before the port opens, so that no request is served
        // by a process that the terminate signal would still kill
        let mut terminate =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())?;
        let listener = tokio::net::TcpListener::bind(addr).await?;
        tracing::info!(%addr, environment = ?config.environment, tiles = modules.iter().map(|m| m.tiles.len()).sum::<usize>(), "serving");
        let state = http::AppState {
            modules: std::sync::Arc::new(modules),
            layout: std::sync::Arc::new(panel),
            pool,
            config,
            mailer,
            mail: deployment,
        };
        axum::serve(
            listener,
            http::router(state).into_make_service_with_connect_info::<SocketAddr>(),
        )
            .with_graceful_shutdown(async move {
                tokio::select! {
                    _ = tokio::signal::ctrl_c() => {}
                    _ = terminate.recv() => {}
                }
            })
            .await?;
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn exit_of(args: &[&str]) -> String {
        exit_with_panel(br#"{"name": "Example Club"}"#, args)
    }

    fn exit_with_panel(panel: &'static [u8], args: &[&str]) -> String {
        let build = Build {
            variant: "test",
            panel,
            panel_file: "/repo/panel-test.json",
        };
        format!("{:?}", run_from(args, |_| None, build, Vec::new()))
    }

    #[test]
    fn a_panel_config_that_does_not_fit_the_build_stops_the_program() {
        let panel = br#"{"name": "Example Club", "tiles": [{"id": "nosuch"}]}"#;
        assert_eq!(
            exit_with_panel(panel, &["skali", "describe"]),
            format!("{:?}", ExitCode::from(2))
        );
    }

    fn any_admin_in(db: &crate::testdb::TestDb) -> bool {
        block_on(async {
            let pool = db.pool().await;
            auth::store::any_admin(&pool).await.unwrap()
        })
    }

    fn migrated_db() -> crate::testdb::TestDb {
        let db = block_on(crate::testdb::TestDb::new());
        block_on(database::migrate_command(Some(&db.url()), &[])).unwrap();
        db
    }

    // A pool belongs to the runtime it was made on, and every `block_on`
    // is its own runtime: the tests below make and use a pool inside one
    // `block_on`, never across two.
    async fn prepared(db: &crate::testdb::TestDb, email: Option<&str>) -> sqlx::PgPool {
        let (pool, _) = prepare(
            Some(db.url()),
            &[],
            "https://club.example",
            email.map(String::from),
        )
        .await
        .unwrap();
        pool
    }

    #[test]
    fn start_up_with_a_bootstrap_email_creates_the_admin_and_a_setup_link() {
        let db = migrated_db();
        let (any_admin, ann, link) = block_on(async {
            let (pool, link) = prepare(
                Some(db.url()),
                &[],
                "https://club.example",
                Some("ann@club.example".into()),
            )
            .await
            .unwrap();
            (
                auth::store::any_admin(&pool).await.unwrap(),
                auth::store::find_user_id(&pool, "ann@club.example")
                    .await
                    .unwrap(),
                link,
            )
        });
        assert!(any_admin);
        assert!(ann.is_some());
        assert!(link.unwrap().starts_with("https://club.example/setup#"));
    }

    #[test]
    fn start_up_without_a_bootstrap_email_creates_no_account() {
        let db = migrated_db();
        let (any_admin, ann) = block_on(async {
            let pool = prepared(&db, None).await;
            (
                auth::store::any_admin(&pool).await.unwrap(),
                auth::store::find_user_id(&pool, "ann@club.example")
                    .await
                    .unwrap(),
            )
        });
        assert!(!any_admin);
        assert!(ann.is_none());
    }

    #[test]
    fn start_up_when_an_admin_exists_changes_nothing() {
        let db = migrated_db();
        let (link, bob) = block_on(async {
            prepared(&db, Some("ann@club.example")).await;
            let (pool, link) = prepare(
                Some(db.url()),
                &[],
                "https://club.example",
                Some("bob@club.example".into()),
            )
            .await
            .unwrap();
            let bob = auth::store::find_user_id(&pool, "bob@club.example")
                .await
                .unwrap();
            (link, bob)
        });
        assert!(link.is_none());
        assert!(bob.is_none());
    }

    #[test]
    fn serve_does_not_start_with_partly_filled_in_mail_settings() {
        let unreachable = "postgres://skali@127.0.0.1:1/none".to_string();
        let refused = serve(
            "127.0.0.1:0".parse().unwrap(),
            Some(unreachable),
            Some("https://club.example".to_string()),
            config::Environment::Production,
            None,
            None,
            Vec::new(),
            PanelLayout::of_all(&[]),
            mail_settings::Deployment::read(|name| {
                (name == "SKALI_SMTP_HOST").then(|| "mail.club.example".to_string())
            }),
        );
        assert_eq!(
            refused.map_err(|error| error.to_string()),
            Err("mail is only partly configured: SKALI_SMTP_FROM is missing".to_string())
        );
    }

    #[test]
    fn serve_does_not_start_with_a_secret_key_that_is_not_one() {
        let unreachable = "postgres://skali@127.0.0.1:1/none".to_string();
        let refused = serve(
            "127.0.0.1:0".parse().unwrap(),
            Some(unreachable),
            Some("https://club.example".to_string()),
            config::Environment::Production,
            None,
            None,
            Vec::new(),
            PanelLayout::of_all(&[]),
            mail_settings::Deployment::read(|name| {
                (name == "SKALI_SECRET_KEY").then(|| "not-a-key".to_string())
            }),
        );
        assert_eq!(
            refused.map_err(|error| error.to_string()),
            Err(
                "SKALI_SECRET_KEY is not 32 bytes in base64; make one with `skali secret-key new`"
                    .to_string()
            )
        );
    }

    #[test]
    fn serve_finishes_the_request_in_progress_and_exits_zero_on_sigterm() {
        use std::io::{Read, Write};
        use std::net::{TcpListener, TcpStream};
        use std::sync::mpsc;
        use std::time::{Duration, Instant};

        // A SIGTERM nobody listens for kills the whole test run. tokio's
        // handler stays for the process once it is installed, so without
        // one in `serve` this test fails below instead.
        block_on(async {
            use tokio::signal::unix::{signal, SignalKind};
            drop(signal(SignalKind::terminate()).unwrap());
        });

        let db = migrated_db();
        let url = db.url();
        let addr = TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap();
        let (exited, exit) = mpsc::channel();
        std::thread::spawn(move || {
            exited.send(exit_of(&[
                "skali",
                "serve",
                "--addr",
                &addr.to_string(),
                "--database-url",
                &url,
                "--public-url",
                "https://club.example",
            ]))
        });

        let deadline = Instant::now() + Duration::from_secs(20);
        let wait = || {
            assert!(Instant::now() < deadline, "serve took too long");
            std::thread::sleep(Duration::from_millis(20));
        };
        let mut stream = loop {
            match TcpStream::connect(addr) {
                Ok(stream) => break stream,
                Err(_) => wait(),
            }
        };
        stream
            .set_read_timeout(Some(Duration::from_secs(20)))
            .unwrap();

        // A request is in progress once the server asks for its body
        let body = r#"{"email": "ann@club.example", "password": "not the password"}"#;
        write!(
            stream,
            "POST /api/auth/login HTTP/1.1\r\nhost: club.example\r\n\
             origin: https://club.example\r\ncontent-type: application/json\r\ncontent-length: {}\r\n\
             expect: 100-continue\r\n\r\n",
            body.len()
        )
        .unwrap();
        let mut reply = [0; 25];
        stream.read_exact(&mut reply).unwrap();
        assert_eq!(&reply, b"HTTP/1.1 100 Continue\r\n\r\n");

        let kill = std::process::Command::new("kill")
            .args(["-TERM", &std::process::id().to_string()])
            .status()
            .unwrap();
        assert!(kill.success());
        while TcpStream::connect(addr).is_ok() {
            wait();
        }

        stream.write_all(body.as_bytes()).unwrap();
        let mut response = String::new();
        stream.read_to_string(&mut response).unwrap();
        assert!(response.starts_with("HTTP/1.1 401"), "{response}");
        assert_eq!(
            exit.recv_timeout(Duration::from_secs(20)).unwrap(),
            format!("{:?}", ExitCode::SUCCESS)
        );
    }

    #[test]
    fn describe_works_without_a_database_url() {
        // describe takes no database URL and never connects
        let success = format!("{:?}", ExitCode::SUCCESS);
        assert_eq!(exit_of(&["skali", "describe"]), success);
    }

    #[test]
    fn seed_is_refused_in_production() {
        let db = block_on(crate::testdb::TestDb::new());
        block_on(database::migrate_command(Some(&db.url()), &[])).unwrap();
        let failure = format!("{:?}", ExitCode::FAILURE);
        let args = [
            "skali",
            "seed",
            "--environment",
            "production",
            "--database-url",
            &db.url(),
        ];
        assert_eq!(exit_of(&args), failure);
        assert!(!any_admin_in(&db));
    }

    #[test]
    fn seed_loads_the_example_users_in_development() {
        let db = block_on(crate::testdb::TestDb::new());
        block_on(database::migrate_command(Some(&db.url()), &[])).unwrap();
        let args = [
            "skali",
            "seed",
            "--environment",
            "development",
            "--database-url",
            &db.url(),
        ];
        assert_eq!(exit_of(&args), format!("{:?}", ExitCode::SUCCESS));
        assert!(any_admin_in(&db));
    }

    #[test]
    fn admin_create_succeeds_on_a_migrated_database() {
        let db = block_on(crate::testdb::TestDb::new());
        block_on(database::migrate_command(Some(&db.url()), &[])).unwrap();
        let args = [
            "skali",
            "admin",
            "create",
            "--email",
            "ann@club.example",
            "--database-url",
            &db.url(),
            "--public-url",
            "https://club.example",
        ];
        assert_eq!(exit_of(&args), format!("{:?}", ExitCode::SUCCESS));
    }

    #[test]
    fn admin_create_without_a_public_url_fails() {
        let args = [
            "skali",
            "admin",
            "create",
            "--email",
            "ann@club.example",
            "--database-url",
            "postgres://nobody@127.0.0.1:1/none",
        ];
        std::env::remove_var("SKALI_PUBLIC_URL");
        assert_eq!(exit_of(&args), format!("{:?}", ExitCode::FAILURE));
    }

    #[test]
    fn migrate_exits_non_zero_when_the_migrator_cannot_run() {
        let failure = format!("{:?}", ExitCode::FAILURE);
        let url = "postgres://nobody@127.0.0.1:1/none";
        assert_eq!(
            exit_of(&["skali", "migrate", "--database-url", url]),
            failure
        );
    }

    async fn migrated_pool() -> (crate::testdb::TestDb, sqlx::PgPool) {
        let db = crate::testdb::TestDb::new().await;
        database::migrate_command(Some(&db.url()), &[])
            .await
            .unwrap();
        let pool = db.pool().await;
        (db, pool)
    }

    #[tokio::test]
    async fn admin_audit_prints_the_entries_as_json_for_an_admin() {
        let (db, pool) = migrated_pool().await;
        auth::admin::create(
            &pool,
            "ann@club.example",
            None,
            "https://club.example",
            chrono::Utc::now(),
        )
        .await
        .unwrap();
        auth::audit::record(
            &pool,
            auth::audit::Actor::Anonymous,
            "login.failed",
            None,
            serde_json::json!({ "email": "bob@club.example" }),
            None,
        )
        .await
        .unwrap();
        let printed = admin_audit(
            Some(&db.url()),
            "Ann@Club.example",
            auth::audit::Filter {
                limit: 50,
                ..Default::default()
            },
            &[],
        )
        .await
        .unwrap();
        let json: serde_json::Value = serde_json::from_str(&printed).unwrap();
        assert_eq!(json["entries"][0]["action"], "login.failed");
    }

    #[tokio::test]
    async fn admin_audit_is_refused_for_a_non_admin() {
        let (db, pool) = migrated_pool().await;
        auth::store::create_or_get_user(&pool, "cy@club.example", None)
            .await
            .unwrap();
        let refused = admin_audit(
            Some(&db.url()),
            "cy@club.example",
            auth::audit::Filter {
                limit: 50,
                ..Default::default()
            },
            &[],
        )
        .await;
        assert!(refused.is_err());
    }

    #[test]
    fn the_audit_command_without_an_acting_admin_fails() {
        let failure = format!("{:?}", ExitCode::FAILURE);
        assert_eq!(exit_of(&["skali", "admin", "audit"]), failure);
    }

    async fn db_with_admin() -> (crate::testdb::TestDb, sqlx::PgPool) {
        let (db, pool) = migrated_pool().await;
        auth::admin::create(
            &pool,
            "ann@club.example",
            None,
            "https://club.example",
            chrono::Utc::now(),
        )
        .await
        .unwrap();
        (db, pool)
    }

    /// A database with the admin Ann and Bo Berg, registered without an
    /// address.
    async fn db_with_registered_user() -> (crate::testdb::TestDb, sqlx::PgPool, i64) {
        let (db, pool) = db_with_admin().await;
        let ann = auth::store::find_user_id(&pool, "ann@club.example")
            .await
            .unwrap()
            .unwrap();
        let bo = auth::store::register_user(&pool, "Bo Berg", ann)
            .await
            .unwrap()
            .id;
        (db, pool, bo)
    }

    #[tokio::test]
    async fn admin_users_invite_prints_the_user_and_link_and_audits_it() {
        let (db, pool) = db_with_admin().await;
        let printed = admin_users_invite(
            Some(&db.url()),
            Some("https://club.example"),
            "ann@club.example",
            "dee@club.example",
            None,
            &[],
        )
        .await
        .unwrap();
        let json: serde_json::Value = serde_json::from_str(&printed).unwrap();
        let entries = auth::audit::list(
            &pool,
            &auth::audit::Filter {
                action: Some("user.created".to_string()),
                limit: 10,
                ..Default::default()
            },
        )
        .await
        .unwrap();
        assert_eq!(
            (
                json["user"]["status"].as_str(),
                json["link"]
                    .as_str()
                    .map(|l| l.starts_with("https://club.example/setup#")),
                entries.len(),
            ),
            (Some("invited"), Some(true), 1)
        );
    }

    #[tokio::test]
    async fn admin_users_list_prints_the_users_for_an_admin_and_refuses_others() {
        let (db, pool) = db_with_admin().await;
        auth::store::create_or_get_user(&pool, "cy@club.example", None)
            .await
            .unwrap();
        let printed = admin_users_list(Some(&db.url()), "ann@club.example", &[]).await;
        let refused = admin_users_list(Some(&db.url()), "cy@club.example", &[]).await;
        let json: serde_json::Value = serde_json::from_str(&printed.unwrap()).unwrap();
        assert_eq!(
            (json["users"].as_array().map(Vec::len), refused.is_err()),
            (Some(2), true)
        );
    }

    #[tokio::test]
    async fn admin_users_list_shows_a_registered_user_with_its_id() {
        let (db, _pool, bo) = db_with_registered_user().await;
        let printed = admin_users_list(Some(&db.url()), "ann@club.example", &[])
            .await
            .unwrap();
        let json: serde_json::Value = serde_json::from_str(&printed).unwrap();
        let listed = json["users"]
            .as_array()
            .unwrap()
            .iter()
            .find(|user| user["display_name"] == "Bo Berg")
            .map(|user| serde_json::json!([user["id"], user["email"], user["status"]]));
        assert_eq!(listed, Some(serde_json::json!([bo, null, "registered"])));
    }

    #[tokio::test]
    async fn admin_users_list_prints_each_users_groups() {
        let (db, pool) = db_with_admin().await;
        let cy = auth::store::create_or_get_user(&pool, "cy@club.example", None)
            .await
            .unwrap();
        auth::store::create_group(&pool, "coaches", "Coaches")
            .await
            .unwrap();
        auth::store::add_member(&pool, "coaches", cy).await.unwrap();
        let printed = admin_users_list(Some(&db.url()), "ann@club.example", &[]).await;
        let json: serde_json::Value = serde_json::from_str(&printed.unwrap()).unwrap();
        let cy = json["users"]
            .as_array()
            .unwrap()
            .iter()
            .find(|u| u["email"] == "cy@club.example")
            .unwrap();
        assert_eq!(cy["groups"], serde_json::json!(["coaches"]));
    }

    #[test]
    fn the_users_commands_without_an_acting_admin_fail() {
        let failure = format!("{:?}", ExitCode::FAILURE);
        assert_eq!(
            exit_of(&["skali", "admin", "users", "list"]),
            failure,
            "list"
        );
        assert_eq!(
            exit_of(&[
                "skali",
                "admin",
                "users",
                "invite",
                "--email",
                "d@club.example"
            ]),
            failure,
            "invite"
        );
    }

    #[tokio::test]
    async fn admin_users_password_link_prints_a_link_and_audits_it_without_the_secret() {
        let (db, pool) = db_with_admin().await;
        auth::store::create_or_get_user(&pool, "cy@club.example", None)
            .await
            .unwrap();
        let printed = admin_users_password_link(
            Some(&db.url()),
            Some("https://club.example"),
            "ann@club.example",
            "Cy@club.example",
            &[],
        )
        .await
        .unwrap();
        let json: serde_json::Value = serde_json::from_str(&printed).unwrap();
        let link = json["link"].as_str().unwrap().to_string();
        let secret = link.split_once('#').unwrap().1;
        let entries = auth::audit::list(
            &pool,
            &auth::audit::Filter {
                action: Some("link.issued".to_string()),
                limit: 10,
                ..Default::default()
            },
        )
        .await
        .unwrap();
        assert_eq!(
            (
                link.starts_with("https://club.example/setup#"),
                entries.len(),
                entries
                    .iter()
                    .any(|e| e.details.to_string().contains(secret)),
            ),
            (true, 1, false)
        );
    }

    #[tokio::test]
    async fn admin_users_disable_enable_and_logout_everywhere_act_and_audit() {
        let (db, pool) = db_with_admin().await;
        let cy = auth::store::create_or_get_user(&pool, "cy@club.example", None)
            .await
            .unwrap();
        auth::store::set_password_hash(&pool, cy, "hash")
            .await
            .unwrap();
        auth::store::activate(&pool, cy).await.unwrap();
        let session = auth::sessions::create(&pool, cy, false, None, None, chrono::Utc::now())
            .await
            .unwrap();
        let run = |change, acting: &'static str| {
            let url = db.url();
            async move { admin_users_change(Some(&url), acting, "Cy@club.example", change, &[]).await }
        };
        let logged_out = run(UserChange::LogoutEverywhere, "ann@club.example").await;
        let still_live = auth::sessions::resolve(&pool, &session, chrono::Utc::now())
            .await
            .unwrap();
        let disabled = run(UserChange::Disable, "ann@club.example").await;
        let status_after_disable = auth::store::load_principal(&pool, cy).await.unwrap();
        let enabled = run(UserChange::Enable, "ann@club.example").await;
        let status_after_enable = auth::store::load_principal(&pool, cy).await.unwrap();
        let refused = run(UserChange::Disable, "cy@club.example").await;
        let actions: Vec<String> = auth::audit::list(
            &pool,
            &auth::audit::Filter {
                limit: 50,
                ..Default::default()
            },
        )
        .await
        .unwrap()
        .into_iter()
        .map(|e| e.action)
        .filter(|a| a.starts_with("user."))
        .collect();
        assert_eq!(
            (
                logged_out.is_ok(),
                still_live,
                disabled.is_ok(),
                status_after_disable.is_none(),
                enabled.is_ok(),
                status_after_enable.is_some(),
                refused.is_err(),
                actions.len(),
            ),
            (true, None, true, true, true, true, true, 3)
        );
    }

    #[tokio::test]
    async fn admin_users_enable_leaves_an_account_with_no_password_invited() {
        let (db, pool) = db_with_admin().await;
        let cy = auth::store::create_or_get_user(&pool, "cy@club.example", None)
            .await
            .unwrap();
        for change in [UserChange::Disable, UserChange::Enable] {
            admin_users_change(
                Some(&db.url()),
                "ann@club.example",
                "cy@club.example",
                change,
                &[],
            )
            .await
            .unwrap();
        }
        let status: String = sqlx::query_scalar("SELECT status FROM skali.users WHERE id = $1")
            .bind(cy)
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(status, "invited");
    }

    #[tokio::test]
    async fn admin_users_make_and_revoke_admin_act_audit_and_guard_the_last_admin() {
        let (db, pool) = db_with_admin().await;
        let ann = auth::store::find_user_id(&pool, "ann@club.example")
            .await
            .unwrap()
            .unwrap();
        auth::store::activate(&pool, ann).await.unwrap();
        let cy = auth::store::create_or_get_user(&pool, "cy@club.example", None)
            .await
            .unwrap();
        let run = |change, acting: &'static str, target: &'static str| {
            let url = db.url();
            async move { admin_users_change(Some(&url), acting, target, change, &[]).await }
        };
        let made = run(UserChange::MakeAdmin, "ann@club.example", "Cy@club.example").await;
        let cy_is_admin = auth::store::load_principal(&pool, cy)
            .await
            .unwrap()
            .map(|p| p.is_admin);
        let revoked = run(
            UserChange::RevokeAdmin,
            "ann@club.example",
            "cy@club.example",
        )
        .await;
        let cy_after = auth::store::load_principal(&pool, cy)
            .await
            .unwrap()
            .map(|p| p.is_admin);
        let last = run(
            UserChange::RevokeAdmin,
            "ann@club.example",
            "ann@club.example",
        )
        .await;
        let actions: Vec<String> = auth::audit::list(
            &pool,
            &auth::audit::Filter {
                limit: 50,
                ..Default::default()
            },
        )
        .await
        .unwrap()
        .into_iter()
        .map(|e| e.action)
        .filter(|a| a.starts_with("user.admin"))
        .collect();
        assert_eq!(
            (
                made.is_ok(),
                cy_is_admin,
                revoked.is_ok(),
                cy_after,
                last.is_err(),
                actions.len()
            ),
            (true, Some(true), true, Some(false), true, 2)
        );
    }
    #[tokio::test]
    async fn admin_users_delete_erases_and_audits_like_the_route_and_is_refused_like_it() {
        let (db, pool) = db_with_admin().await;
        let ann = auth::store::find_user_id(&pool, "ann@club.example")
            .await
            .unwrap()
            .unwrap();
        auth::store::activate(&pool, ann).await.unwrap();
        let cy = auth::store::create_or_get_user(&pool, "cy@club.example", None)
            .await
            .unwrap();
        let run = |acting: &'static str, target: &'static str| {
            let url = db.url();
            async move { admin_users_delete(Some(&url), acting, target, &[]).await }
        };
        let without_acting = exit_of(&[
            "skali",
            "admin",
            "users",
            "delete",
            "--email",
            "cy@club.example",
        ]);
        let by_non_admin = run("cy@club.example", "ann@club.example").await;
        let own = run("ann@club.example", "Ann@club.example").await;
        let unknown = run("ann@club.example", "dee@club.example").await;
        let deleted = run("ann@club.example", "Cy@club.example").await;
        let again = run("ann@club.example", "cy@club.example").await;
        let listed = admin_users_list(Some(&db.url()), "ann@club.example", &[])
            .await
            .unwrap();
        let entries: Vec<_> = auth::audit::list(
            &pool,
            &auth::audit::Filter {
                action: Some("user.deleted".to_string()),
                limit: 10,
                ..Default::default()
            },
        )
        .await
        .unwrap()
        .into_iter()
        .map(|e| (e.actor_user_id, e.target_kind, e.target_id, e.details, e.ip))
        .collect();
        assert_eq!(
            (
                without_acting,
                by_non_admin,
                own,
                unknown,
                deleted,
                again,
                listed.contains("cy@club.example"),
                listed.contains("ann@club.example"),
                entries,
            ),
            (
                format!("{:?}", ExitCode::FAILURE),
                Err("cy@club.example is not an admin".to_string()),
                Err("refused: an admin cannot delete their own account".to_string()),
                Err("dee@club.example is not an account".to_string()),
                Ok(r#"{"ok":true}"#.to_string()),
                Err("cy@club.example is not an account".to_string()),
                false,
                true,
                vec![(
                    Some(ann),
                    Some("user".to_string()),
                    Some(cy.to_string()),
                    serde_json::json!({}),
                    None,
                )],
            )
        );
    }

    #[tokio::test]
    async fn admin_groups_commands_act_like_the_routes_and_are_audited_and_admin_only() {
        let (db, pool) = db_with_admin().await;
        auth::store::create_or_get_user(&pool, "cy@club.example", None)
            .await
            .unwrap();
        let run = |acting: &'static str, command: GroupsCommand| {
            let url = db.url();
            async move { admin_groups(Some(&url), acting, command, &[]).await }
        };
        let name = || "board".to_string();
        let created = run(
            "ann@club.example",
            GroupsCommand::Create {
                name: name(),
                title: Some("The board".to_string()),
            },
        )
        .await;
        let added = run(
            "ann@club.example",
            GroupsCommand::AddMember {
                name: name(),
                who: "Cy@club.example".into(),
            },
        )
        .await;
        let renamed = run(
            "ann@club.example",
            GroupsCommand::Rename {
                name: name(),
                to: "committee".to_string(),
            },
        )
        .await;
        let listed = run("ann@club.example", GroupsCommand::List).await.unwrap();
        let refused = run("cy@club.example", GroupsCommand::List).await;
        let reserved = run(
            "ann@club.example",
            GroupsCommand::Create {
                name: "admin".to_string(),
                title: None,
            },
        )
        .await;
        let removed_member = run(
            "ann@club.example",
            GroupsCommand::RemoveMember {
                name: "committee".to_string(),
                who: "cy@club.example".into(),
            },
        )
        .await;
        let removed = run(
            "ann@club.example",
            GroupsCommand::Remove {
                name: "committee".to_string(),
            },
        )
        .await;
        let json: serde_json::Value = serde_json::from_str(&listed).unwrap();
        let mut actions: Vec<String> = auth::audit::list(
            &pool,
            &auth::audit::Filter {
                limit: 50,
                ..Default::default()
            },
        )
        .await
        .unwrap()
        .into_iter()
        .map(|e| e.action)
        .filter(|a| a.starts_with("group."))
        .collect();
        actions.reverse();
        assert_eq!(
            (
                created.is_ok(),
                added.is_ok(),
                renamed.is_ok(),
                json["groups"][0]["name"].clone(),
                json["groups"][0]["members"].as_array().map(Vec::len),
                refused.is_err(),
                reserved.is_err(),
                removed_member.is_ok(),
                removed.is_ok(),
                actions,
            ),
            (
                true,
                true,
                true,
                serde_json::json!("committee"),
                Some(1),
                true,
                true,
                true,
                true,
                [
                    "group.created",
                    "group.member_added",
                    "group.renamed",
                    "group.member_removed",
                    "group.removed"
                ]
                .map(String::from)
                .to_vec()
            )
        );
    }

    #[tokio::test]
    async fn admin_tiles_commands_act_like_the_routes_and_are_audited_and_admin_only() {
        use skali_module_api::{Permission, Rule, Tile};
        let (db, pool) = db_with_admin().await;
        auth::store::create_or_get_user(&pool, "cy@club.example", None)
            .await
            .unwrap();
        let modules = vec![
            Module::new("hello")
                .tile(Tile::new("hello").available_with("hello.read"))
                .permissions([Permission::new("read", Rule::Public)]),
            Module::new("board")
                .tile(Tile::new("board").available_with("board.read"))
                .permissions([Permission::new("read", Rule::LoggedIn)]),
        ];
        auth::store::record_tiles_seen(&pool, &modules)
            .await
            .unwrap();
        let run = |acting: &'static str, command: TilesCommand| {
            let url = db.url();
            let modules = modules.clone();
            async move {
                admin_tiles(
                    Some(&url),
                    acting,
                    command,
                    &modules,
                    &PanelLayout::of_all(&modules),
                )
                .await
            }
        };
        let grant = |tile: &str, kind: &str| TilesCommand::Grant {
            tile: tile.to_string(),
            kind: Some(kind.to_string()),
            group: None,
            user: None,
            id: None,
        };
        let granted = run("ann@club.example", grant("hello", "public")).await;
        let refused_rule = run("ann@club.example", grant("board", "public")).await;
        let refused_user = run("cy@club.example", TilesCommand::List).await;
        let listed = run("ann@club.example", TilesCommand::List).await.unwrap();
        let revoked = run(
            "ann@club.example",
            TilesCommand::Revoke {
                tile: "hello".to_string(),
                kind: Some("public".to_string()),
                group: None,
                user: None,
                id: None,
            },
        )
        .await;
        let json: serde_json::Value = serde_json::from_str(&listed).unwrap();
        let mut actions: Vec<String> = auth::audit::list(
            &pool,
            &auth::audit::Filter {
                limit: 50,
                ..Default::default()
            },
        )
        .await
        .unwrap()
        .into_iter()
        .map(|e| e.action)
        .filter(|a| a.starts_with("tile."))
        .collect();
        actions.reverse();
        assert_eq!(
            (
                granted.is_ok(),
                refused_rule.is_err(),
                refused_user.is_err(),
                json["tiles"][0].clone(),
                revoked.is_ok(),
                actions,
            ),
            (
                true,
                true,
                true,
                serde_json::json!({
                    "id": "hello", "module": "hello", "title": "",
                    "rule": { "kind": "public" }, "enabled": true, "grants": ["public"],
                    "permission": "hello.read", "on_panel": true
                }),
                true,
                ["tile.granted", "tile.revoked"].map(String::from).to_vec()
            )
        );
    }

    #[tokio::test]
    async fn admin_tiles_list_gives_the_plain_title_in_a_swedish_deployment() {
        use skali_module_api::Tile;
        let (db, _pool) = db_with_admin().await;
        let modules = vec![Module::new("board").tile(
            Tile::new("board")
                .title("Board")
                .title_in("sv", "Styrelsen")
                .available_with("board.read"),
        )];
        let mut layout = PanelLayout::of_all(&modules);
        layout.language = Some(Language::Sv);
        let listed = admin_tiles(
            Some(&db.url()),
            "ann@club.example",
            TilesCommand::List,
            &modules,
            &layout,
        )
        .await
        .unwrap();
        let json: serde_json::Value = serde_json::from_str(&listed).unwrap();
        assert_eq!(json["tiles"][0]["title"], "Board");
    }

    #[tokio::test]
    async fn admin_tiles_grant_and_revoke_take_a_group() {
        use skali_module_api::{Permission, Rule, Tile};
        let (db, pool) = db_with_admin().await;
        auth::store::create_group(&pool, "board", "Board")
            .await
            .unwrap();
        let modules = vec![Module::new("board")
            .tile(Tile::new("board").available_with("board.read"))
            .permissions([Permission::new("read", Rule::LoggedIn)])];
        let url = db.url();
        let run = |command: TilesCommand| {
            let (url, modules) = (url.clone(), modules.clone());
            async move {
                admin_tiles(
                    Some(&url),
                    "ann@club.example",
                    command,
                    &modules,
                    &PanelLayout::of_all(&modules),
                )
                .await
            }
        };
        let tile = || "board".to_string();
        let granted = run(TilesCommand::Grant {
            tile: tile(),
            kind: None,
            group: Some("board".to_string()),
            user: None,
            id: None,
        })
        .await;
        let listed = run(TilesCommand::List).await.unwrap();
        let revoked = run(TilesCommand::Revoke {
            tile: tile(),
            kind: None,
            group: Some("board".to_string()),
            user: None,
            id: None,
        })
        .await;
        let json: serde_json::Value = serde_json::from_str(&listed).unwrap();
        let actions: Vec<String> = auth::audit::list(
            &pool,
            &auth::audit::Filter {
                limit: 50,
                ..Default::default()
            },
        )
        .await
        .unwrap()
        .into_iter()
        .map(|e| e.action)
        .filter(|a| a.starts_with("tile."))
        .collect();
        assert_eq!(
            (
                granted.is_ok(),
                json["tiles"][0]["grants"].clone(),
                revoked.is_ok(),
                actions
            ),
            (
                true,
                serde_json::json!([{ "group": "board" }]),
                true,
                ["tile.revoked", "tile.granted"].map(String::from).to_vec()
            )
        );
    }

    #[tokio::test]
    async fn admin_tiles_grant_and_revoke_take_a_user() {
        use skali_module_api::{Permission, Rule, Tile};
        let (db, pool) = db_with_admin().await;
        let cy = auth::store::create_or_get_user(&pool, "cy@club.example", None)
            .await
            .unwrap();
        let modules = vec![Module::new("board")
            .tile(Tile::new("board").available_with("board.read"))
            .permissions([Permission::new("read", Rule::LoggedIn)])];
        let url = db.url();
        let run = |command: TilesCommand| {
            let (url, modules) = (url.clone(), modules.clone());
            async move {
                admin_tiles(
                    Some(&url),
                    "ann@club.example",
                    command,
                    &modules,
                    &PanelLayout::of_all(&modules),
                )
                .await
            }
        };
        let tile = || "board".to_string();
        let grant = |email: &str| TilesCommand::Grant {
            tile: tile(),
            kind: None,
            group: None,
            user: Some(email.to_string()),
            id: None,
        };
        let granted = run(grant("cy@club.example")).await;
        let unknown = run(grant("nobody@club.example")).await;
        let listed = run(TilesCommand::List).await.unwrap();
        let revoked = run(TilesCommand::Revoke {
            tile: tile(),
            kind: None,
            group: None,
            user: Some("cy@club.example".to_string()),
            id: None,
        })
        .await;
        let json: serde_json::Value = serde_json::from_str(&listed).unwrap();
        let actions: Vec<String> = auth::audit::list(
            &pool,
            &auth::audit::Filter {
                limit: 50,
                ..Default::default()
            },
        )
        .await
        .unwrap()
        .into_iter()
        .map(|e| e.action)
        .filter(|a| a.starts_with("tile."))
        .collect();
        assert_eq!(
            (
                granted.is_ok(),
                unknown,
                json["tiles"][0]["grants"].clone(),
                revoked.is_ok(),
                actions
            ),
            (
                true,
                Err("there is no user nobody@club.example".to_string()),
                serde_json::json!([{ "user": cy }]),
                true,
                ["tile.revoked", "tile.granted"].map(String::from).to_vec()
            )
        );
    }

    /// `admin tiles grant` or `revoke` with `--id`, as the admin of a build
    /// with the one tile "board".
    async fn admin_tiles_by_id(
        db: &crate::testdb::TestDb,
        revoke: bool,
        tile: &str,
        id: i64,
    ) -> Result<(), String> {
        use skali_module_api::{Permission, Rule, Tile};
        let modules = vec![Module::new("board")
            .tile(Tile::new("board").available_with("board.read"))
            .permissions([Permission::new("read", Rule::LoggedIn)])];
        let (tile, kind, group, user, id) = (tile.to_string(), None, None, None, Some(id));
        let command = if revoke {
            TilesCommand::Revoke {
                tile,
                kind,
                group,
                user,
                id,
            }
        } else {
            TilesCommand::Grant {
                tile,
                kind,
                group,
                user,
                id,
            }
        };
        admin_tiles(
            Some(&db.url()),
            "ann@club.example",
            command,
            &modules,
            &PanelLayout::of_all(&modules),
        )
        .await
        .map(|_| ())
    }

    #[tokio::test]
    async fn admin_tiles_grant_and_revoke_of_no_account_say_there_is_no_such_user() {
        let (db, _pool) = db_with_admin().await;
        let granted = admin_tiles_by_id(&db, false, "board", 999).await;
        let revoked = admin_tiles_by_id(&db, true, "board", 999).await;
        let refused = Err("there is no such user".to_string());
        assert_eq!((granted, revoked), (refused.clone(), refused));
    }

    #[tokio::test]
    async fn admin_tiles_of_an_unknown_tile_or_a_missing_grant_keep_their_message() {
        let (db, pool) = db_with_admin().await;
        let cy = auth::store::create_or_get_user(&pool, "cy@club.example", None)
            .await
            .unwrap();
        let unknown_tile = admin_tiles_by_id(&db, false, "nothing", cy).await;
        let unknown_both = admin_tiles_by_id(&db, false, "nothing", 999).await;
        let unknown_both_revoked = admin_tiles_by_id(&db, true, "nothing", 999).await;
        let missing_grant = admin_tiles_by_id(&db, true, "board", cy).await;
        let kept = Err("there is no such tile or grant".to_string());
        assert_eq!(
            (
                unknown_tile,
                unknown_both,
                unknown_both_revoked,
                missing_grant
            ),
            (kept.clone(), kept.clone(), kept.clone(), kept)
        );
    }

    #[test]
    fn a_user_grant_is_not_combined_with_a_kind_or_a_group() {
        use clap::Parser;
        for verb in ["grant", "revoke"] {
            let parses = |rest: &[&str]| {
                let command = ["skali", "admin", "tiles", verb, "board"];
                Cli::try_parse_from(
                    command
                        .iter()
                        .chain(rest)
                        .chain(&["--as", "a@club.example"]),
                )
                .is_ok()
            };
            assert_eq!(
                (
                    parses(&["--user", "cy@club.example"]),
                    parses(&["logged_in", "--user", "cy@club.example"]),
                    parses(&["--group", "board", "--user", "cy@club.example"]),
                    parses(&[]),
                ),
                (true, false, false, false),
                "{verb}"
            );
        }
    }

    #[test]
    fn the_groups_commands_without_an_acting_admin_fail() {
        let failure = format!("{:?}", ExitCode::FAILURE);
        assert_eq!(exit_of(&["skali", "admin", "groups", "list"]), failure);
    }

    #[tokio::test]
    async fn admin_tiles_enable_and_disable_are_audited() {
        use skali_module_api::Tile;
        let (db, pool) = db_with_admin().await;
        let modules = vec![Module::new("board").tile(Tile::new("board"))];
        let url = db.url();
        let run = |acting: &'static str, command: TilesCommand| {
            let (url, modules) = (url.clone(), modules.clone());
            async move {
                admin_tiles(
                    Some(&url),
                    acting,
                    command,
                    &modules,
                    &PanelLayout::of_all(&modules),
                )
                .await
            }
        };
        let tile = || "board".to_string();
        let ann = "ann@club.example";
        let refused = run("cy@club.example", TilesCommand::Disable { tile: tile() }).await;
        let results = [
            run(ann, TilesCommand::Disable { tile: tile() }).await,
            run(ann, TilesCommand::Enable { tile: tile() }).await,
        ];
        let settings = auth::store::load_tile_settings(&pool).await.unwrap();
        let mut actions: Vec<String> = auth::audit::list(
            &pool,
            &auth::audit::Filter {
                limit: 50,
                ..Default::default()
            },
        )
        .await
        .unwrap()
        .into_iter()
        .map(|e| e.action)
        .filter(|a| a.starts_with("tile."))
        .collect();
        actions.reverse();
        assert_eq!(
            (
                refused.is_err(),
                results.iter().all(Result::is_ok),
                settings["board"].enabled,
                actions,
            ),
            (
                true,
                true,
                true,
                ["tile.disabled", "tile.enabled"].map(String::from).to_vec()
            )
        );
    }

    #[tokio::test]
    async fn settings_timezone_prints_the_zone_and_sets_it_as_the_admin() {
        let (db, pool) = db_with_admin().await;
        let url = db.url();
        let run = |acting: &'static str, name: Option<&'static str>| {
            let url = url.clone();
            async move { settings_timezone(Some(&url), acting, name, &[]).await }
        };
        let ann = "ann@club.example";
        let first = run(ann, None).await;
        let set = run(ann, Some("Pacific/Auckland")).await;
        let unknown = run(ann, Some("Europe/Atlantis")).await;
        let refused = run("cy@club.example", Some("Europe/Helsinki")).await;
        let last = run(ann, None).await;
        let filter = auth::audit::Filter {
            action: Some("settings.timezone_set".to_string()),
            limit: 50,
            ..Default::default()
        };
        let entries: Vec<_> = auth::audit::list(&pool, &filter)
            .await
            .unwrap()
            .into_iter()
            .map(|entry| (entry.actor_user_id, entry.details))
            .collect();
        let ann = auth::store::find_user_id(&pool, ann).await.unwrap();
        assert_eq!(
            (first, set, unknown, refused, last, entries),
            (
                Ok("Europe/Stockholm".to_string()),
                Ok("Pacific/Auckland".to_string()),
                Err("there is no timezone Europe/Atlantis in the tz database".to_string()),
                Err("cy@club.example is not an admin".to_string()),
                Ok("Pacific/Auckland".to_string()),
                vec![(
                    ann,
                    serde_json::json!({ "from": "Europe/Stockholm", "to": "Pacific/Auckland" })
                )]
            )
        );
    }

    #[tokio::test]
    async fn settings_language_prints_the_language_and_its_source_and_sets_it() {
        let (db, pool) = db_with_admin().await;
        let url = db.url();
        let run = |acting: &'static str, name: Option<&'static str>, config: &'static str| {
            let url = url.clone();
            async move {
                let layout = panel_config::parse(config.as_bytes(), &[]).expect("a valid config");
                settings_language(Some(&url), acting, name, &[], &layout).await
            }
        };
        let ann = "ann@club.example";
        let plain = r#"{"name": "Example Club"}"#;
        let swedish = r#"{"name": "Example Club", "language": "sv"}"#;
        let default = run(ann, None, plain).await;
        let configured = run(ann, None, swedish).await;
        let set = run(ann, Some("en"), swedish).await;
        let unknown = run(ann, Some("xx"), swedish).await;
        let refused = run("cy@club.example", Some("sv"), swedish).await;
        let last = run(ann, None, swedish).await;
        let filter = auth::audit::Filter {
            action: Some("settings.language_set".to_string()),
            limit: 50,
            ..Default::default()
        };
        let entries: Vec<_> = auth::audit::list(&pool, &filter)
            .await
            .unwrap()
            .into_iter()
            .map(|entry| (entry.actor_user_id, entry.details))
            .collect();
        let ann = auth::store::find_user_id(&pool, ann).await.unwrap();
        assert_eq!(
            (default, configured, set, unknown, refused, last, entries),
            (
                Ok("en (the default)".to_string()),
                Ok("sv (from the panel config)".to_string()),
                Ok("en (chosen by an admin)".to_string()),
                Err("there is no language xx; choose en or sv".to_string()),
                Err("cy@club.example is not an admin".to_string()),
                Ok("en (chosen by an admin)".to_string()),
                vec![(ann, serde_json::json!({ "to": "en" }))]
            )
        );
    }

    #[test]
    fn settings_timezone_without_an_acting_admin_fails() {
        let failure = format!("{:?}", ExitCode::FAILURE);
        assert_eq!(exit_of(&["skali", "settings", "timezone"]), failure);
    }

    #[test]
    fn help_shows_the_value_of_no_variable_that_could_be_secret() {
        use skali_module_api::{clap::Arg, Command, Permission, Rule, Tile};
        // A module's own argument stands for one added later
        let add = clap::Command::new("add").arg(Arg::new("key").long("key").env("SKALI_TEST_KEY"));
        let modules = || {
            vec![Module::new("notes")
                .tile(Tile::new("notes").available_with("notes.read"))
                .permissions([Permission::new("read", Rule::LoggedIn)])
                .commands([Command::new(
                    clap::Command::new("pages").subcommand(add.clone()),
                    "read",
                    |_, _| async { Ok(String::new()) },
                )])]
        };
        fn print_help(command: &clap::Command, line: &[String], modules: &dyn Fn() -> Vec<Module>) {
            let build = Build {
                variant: "test",
                panel: br#"{"name": "Example Club"}"#,
                panel_file: "/repo/panel-test.json",
            };
            println!("=== {}", line.join(" "));
            let _ = run_from(
                [line, &["--help".to_string()]].concat(),
                |_| None,
                build,
                modules(),
            );
            for sub in command.get_subcommands() {
                let line = [line, &[sub.get_name().to_string()]].concat();
                print_help(sub, &line, modules);
            }
        }
        // clap reads a variable when the command line is defined, so this test
        // runs itself again, in a process that has the variables set
        if std::env::var_os("SKALI_TEST_PRINT_HELP").is_some() {
            let program =
                Cli::command().subcommands(modules().iter().filter_map(commands::subcommand));
            print_help(&program, &["skali".to_string()], &modules);
            return;
        }
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "help_shows_the_value_of_no_variable_that_could_be_secret",
                "--nocapture",
            ])
            .env("SKALI_TEST_PRINT_HELP", "1")
            .env(
                "SKALI_DATABASE_URL",
                "postgres://skali:made-up-password@db.example/skali",
            )
            .env("SKALI_BOOTSTRAP_ADMIN_EMAIL", "first.admin@club.example")
            .env("SKALI_TEST_KEY", "made-up-key")
            .output()
            .unwrap();
        let help = String::from_utf8(output.stdout).unwrap();
        let shown: Vec<&str> = [
            "made-up-password",
            "first.admin@club.example",
            "made-up-key",
        ]
        .into_iter()
        .filter(|value| help.contains(value))
        .collect();
        let unnamed: Vec<&str> = [
            "skali migrate",
            "skali admin users invite",
            "skali notes pages add",
        ]
        .into_iter()
        .filter(|path| {
            let section = help.split("=== ").find(|s| s.lines().next() == Some(path));
            !section.is_some_and(|s| s.contains("SKALI_DATABASE_URL"))
        })
        .collect();
        assert_eq!((shown, unnamed), (vec![], vec![]));
    }

    #[test]
    fn the_layout_has_no_admin_commands() {
        let unknown = |args: &[&str]| {
            let args = ["skali", "admin"].iter().chain(args);
            Cli::try_parse_from(args)
                .is_err_and(|error| error.kind() == clap::error::ErrorKind::InvalidSubcommand)
        };
        assert!(unknown(&["panel", "show"]));
        assert!(unknown(&["sections", "list"]));
        assert!(unknown(&["tiles", "visibility", "board", "hidden"]));
        assert!(unknown(&["tiles", "position", "board", "1"]));
        assert!(unknown(&["tiles", "section", "board", "1"]));
    }

    #[tokio::test]
    async fn admin_roles_commands_act_like_the_routes_and_are_audited_and_admin_only() {
        use skali_module_api::{Permission, Rule, ScopeType};
        let (db, pool) = db_with_admin().await;
        auth::store::create_or_get_user(&pool, "cy@club.example", None)
            .await
            .unwrap();
        let modules = [Module::new("board")
            .permissions([Permission::new("coach", Rule::scoped("coach", "team"))])
            .scope_types([ScopeType::new("team", "Team")])];
        let run = |acting: &'static str, command: RolesCommand| {
            let url = db.url();
            let modules = modules.clone();
            async move { admin_roles(Some(&url), acting, command, &modules).await }
        };
        let coach = |role: &str| RolesCommand::Assign {
            who: "Cy@club.example".into(),
            role: role.to_string(),
            scope_type: "team".to_string(),
            scope_id: "u12-white".to_string(),
        };
        let assigned = run("ann@club.example", coach("coach")).await;
        let unknown = run("ann@club.example", coach("pilot")).await;
        let refused = run("cy@club.example", RolesCommand::List).await;
        let listed = run("ann@club.example", RolesCommand::List).await.unwrap();
        let cy = auth::store::find_user_id(&pool, "cy@club.example")
            .await
            .unwrap()
            .unwrap();
        let held = auth::store::load_principal(&pool, cy)
            .await
            .unwrap()
            .unwrap()
            .scoped_roles
            .len();
        let removed = run(
            "ann@club.example",
            RolesCommand::Remove {
                who: "cy@club.example".into(),
                role: "coach".to_string(),
                scope_type: "team".to_string(),
                scope_id: "u12-white".to_string(),
            },
        )
        .await;
        let mut actions: Vec<String> = auth::audit::list(
            &pool,
            &auth::audit::Filter {
                limit: 50,
                ..Default::default()
            },
        )
        .await
        .unwrap()
        .into_iter()
        .map(|e| e.action)
        .filter(|a| a.starts_with("scoped_role."))
        .collect();
        actions.reverse();
        let json: serde_json::Value = serde_json::from_str(&listed).unwrap();
        assert_eq!(
            (
                assigned.is_ok(),
                unknown.is_err(),
                refused.is_err(),
                json["modules"][0]["roles"].clone(),
                held,
                removed.is_ok(),
                actions,
            ),
            (
                true,
                true,
                true,
                serde_json::json!(["coach"]),
                1,
                true,
                ["scoped_role.assigned", "scoped_role.removed"]
                    .map(String::from)
                    .to_vec()
            )
        );
    }

    #[test]
    fn admin_users_register_adds_a_user_without_an_address_who_is_then_named_by_id() {
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let db = runtime.block_on(async { db_with_admin().await.0 });
        let url = db.url();
        let users = |args: &[&str]| {
            let line = [
                &["skali", "admin", "users"][..],
                args,
                &["--database-url", &url, "--as", "ann@club.example"],
            ]
            .concat();
            exit_of(&line)
        };
        let status_of_bo = || {
            runtime.block_on(async {
                let pool = db.pool().await;
                sqlx::query_as::<_, (i64, String)>(
                    "SELECT id, status FROM skali.users WHERE display_name = 'Bo Berg'
                        OR deleted_at IS NOT NULL",
                )
                .fetch_one(&pool)
                .await
                .unwrap()
            })
        };
        let registered = users(&["register", "--name", "Bo Berg"]);
        let (bo, status) = status_of_bo();
        let bo = bo.to_string();
        let link = users(&["password-link", "--id", &bo]);
        let both = users(&["delete", "--id", &bo, "--email", "ann@club.example"]);
        let deleted = users(&["delete", "--id", &bo]);
        assert_eq!(
            (registered, status, link, both, deleted, status_of_bo().1),
            (
                format!("{:?}", ExitCode::SUCCESS),
                "registered".to_string(),
                format!("{:?}", ExitCode::FAILURE),
                format!("{:?}", ExitCode::from(2)),
                format!("{:?}", ExitCode::SUCCESS),
                "deleted".to_string(),
            )
        );
        // Dropped on a runtime, which dropping the database needs
        runtime.block_on(async { drop(db) });
    }

    #[test]
    fn admin_groups_roles_and_tiles_name_a_user_by_id_as_well_as_by_email() {
        use skali_module_api::{Permission, Rule, ScopeType, Tile};
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let (db, pool, bo) = runtime.block_on(db_with_registered_user());
        let (url, id) = (db.url(), bo.to_string());
        let admin = |args: &[&str]| {
            let line = [
                &["skali", "admin"][..],
                args,
                &["--database-url", &url, "--as", "ann@club.example"],
            ]
            .concat();
            let build = Build {
                variant: "test",
                panel: br#"{"name": "Example Club"}"#,
                panel_file: "/repo/panel-test.json",
            };
            let modules = vec![Module::new("board")
                .tile(Tile::new("board").available_with("board.read"))
                .permissions([
                    Permission::new("read", Rule::LoggedIn),
                    Permission::new("coach", Rule::scoped("coach", "team")),
                ])
                .scope_types([ScopeType::new("team", "Team")])];
            format!("{:?}", run_from(line, |_| None, build, modules))
        };
        // What Bo has: groups, scoped roles and the grants of the tile
        let held = || {
            runtime.block_on(async {
                let users = auth::store::list_users(&pool).await.unwrap();
                let user = users.iter().find(|user| user.id == bo).unwrap();
                let tiles = auth::store::load_tile_settings(&pool).await.unwrap();
                (
                    user.groups.len(),
                    user.scoped_roles.len(),
                    tiles.get("board").map_or(0, |tile| tile.grants.len()),
                )
            })
        };
        let role = [
            "--role",
            "coach",
            "--scope-type",
            "team",
            "--scope-id",
            "u12",
        ];
        let assign = |who: &[&str]| admin(&[&["roles", "assign"][..], who, &role].concat());
        let unassign = |who: &[&str]| admin(&[&["roles", "remove"][..], who, &role].concat());
        let added = [
            admin(&["groups", "create", "--name", "coaches"]),
            admin(&["groups", "add-member", "--name", "coaches", "--id", &id]),
            assign(&["--id", &id]),
            admin(&["tiles", "grant", "board", "--id", &id]),
        ];
        let given = held();
        let removed = [
            admin(&["groups", "remove-member", "--name", "coaches", "--id", &id]),
            unassign(&["--id", &id]),
            admin(&["tiles", "revoke", "board", "--id", &id]),
        ];
        let taken = held();
        let email = "ann@club.example";
        let both = ["--email", email, "--id", &id];
        let refused = [
            admin(&["groups", "add-member", "--name", "coaches"]),
            admin(&[&["groups", "remove-member", "--name", "coaches"][..], &both].concat()),
            assign(&[]),
            unassign(&both),
            admin(&["tiles", "grant", "board"]),
            admin(&["tiles", "revoke", "board", "--user", email, "--id", &id]),
        ];
        let success = format!("{:?}", ExitCode::SUCCESS);
        let usage = format!("{:?}", ExitCode::from(2));
        assert_eq!(
            (
                added.to_vec(),
                given,
                removed.to_vec(),
                taken,
                refused.to_vec()
            ),
            (
                vec![success.clone(); 4],
                (1, 1, 1),
                vec![success; 3],
                (0, 0, 0),
                vec![usage; 6],
            )
        );
        // Dropped on a runtime, which dropping the database needs
        runtime.block_on(async { drop(db) });
    }

    #[test]
    fn admin_users_set_address_invites_a_registered_user_and_mails_the_link() {
        // On a runtime of its own, which answers while the command runs
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let server = runtime.block_on(crate::fake_smtp::FakeSmtp::accepting());
        let (db, pool, bo) = runtime.block_on(db_with_registered_user());
        let (url, id, port) = (db.url(), bo.to_string(), server.port.to_string());
        let line = [
            &["skali", "admin", "users", "set-address", "--id", &id][..],
            &["--email", " Bo@Club.example "],
            &["--database-url", &url, "--as", "ann@club.example"],
            &["--public-url", "https://club.example"],
        ]
        .concat();
        let variable = |name: &str| match name {
            "SKALI_SMTP_HOST" => Some("127.0.0.1".to_string()),
            "SKALI_SMTP_PORT" => Some(port.clone()),
            "SKALI_SMTP_TLS" => Some("none".to_string()),
            "SKALI_SMTP_FROM" => Some("panel@club.example".to_string()),
            _ => None,
        };
        let build = Build {
            variant: "test",
            panel: br#"{"name": "Example Club"}"#,
            panel_file: "/repo/panel-test.json",
        };
        let ran = format!("{:?}", run_from(line, variable, build, Vec::new()));
        let after = runtime.block_on(auth::store::summary(&pool, bo));
        let after = after.unwrap().unwrap();
        // The mail's lines are folded, so only the start of the link is looked for
        let mailed: Vec<_> = server
            .mails()
            .into_iter()
            .map(|mail| {
                let link = mail.data.contains("https://club.example/setup#");
                (mail.recipients, link)
            })
            .collect();
        assert_eq!(
            (ran, after.status, after.email, mailed),
            (
                format!("{:?}", ExitCode::SUCCESS),
                "invited".to_string(),
                Some("bo@club.example".to_string()),
                vec![(vec!["bo@club.example".to_string()], true)],
            )
        );
        // Dropped on a runtime, which dropping the database needs
        runtime.block_on(async { drop(db) });
    }

    #[tokio::test]
    async fn admin_users_set_address_prints_the_link_and_refuses_an_address_that_is_taken() {
        let (db, _pool, bo) = db_with_registered_user().await;
        let mut state = cli_state(
            Some(&db.url()),
            Vec::new(),
            PanelLayout::of_all(&[]),
            mail_settings::Deployment::read(|_: &str| None),
        )
        .await
        .unwrap();
        state.config.public_url = "https://club.example".to_string();
        let set =
            |email: &'static str| admin_users_set_address(&state, "ann@club.example", bo, email);
        let taken = set("ann@club.example").await;
        let printed: serde_json::Value =
            serde_json::from_str(&set("bo@club.example").await.unwrap()).unwrap();
        assert_eq!(
            (
                taken,
                printed["user"]["status"].as_str(),
                printed["link"]
                    .as_str()
                    .map(|link| link.starts_with("https://club.example/setup#")),
                printed["mail"].as_str(),
            ),
            (
                Err("ann@club.example is already an account".to_string()),
                Some("invited"),
                Some(true),
                Some("not_configured"),
            )
        );
    }
}
