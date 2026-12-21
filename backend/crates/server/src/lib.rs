//! The skali program as a library.
//!
//! A build of skali is this library plus the tiles of one variant. The
//! build generates a small `main` that hands the tiles to [`run`]:
//!
//! ```ignore
//! fn main() -> std::process::ExitCode {
//!     skali_server::run(skali_server::Build { variant: "demo" }, vec![tile_hello::module()])
//! }
//! ```

mod auth;
mod config;
mod database;
mod describe;
mod http;
mod logging;
mod migrate;
#[cfg(test)]
mod testdb;
mod validate;

use std::net::SocketAddr;
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use skali_module_api::Module;

pub use describe::describe;
pub use migrate::{migrate, pending, MigrateError, Report};
pub use validate::validate;

/// What the build knows about itself.
#[derive(Debug, Clone, Copy)]
pub struct Build {
    /// The variant this program was built from (`variants/<name>.toml`).
    pub variant: &'static str,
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
    /// Manage the admins
    Admin {
        /// The admin acting, by email; the commands that act as an admin need it
        #[arg(long = "as", global = true)]
        acting: Option<String>,
        #[command(subcommand)]
        command: AdminCommand,
    },
    /// Print what this build contains: variant, tiles, permissions
    Describe {
        /// Machine-readable output
        #[arg(long)]
        json: bool,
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
}

/// Runs the skali program with the tiles of this build.
///
/// The set of tiles is checked first; a build with an invalid set does
/// not start.
pub fn run(build: Build, modules: Vec<Module>) -> ExitCode {
    let cli = Cli::parse();
    logging::init();
    execute(cli, build, modules)
}

fn execute(cli: Cli, build: Build, modules: Vec<Module>) -> ExitCode {
    let problems = validate(&modules);
    if !problems.is_empty() {
        for problem in &problems {
            tracing::error!(problem = %problem, "invalid tile set");
        }
        return ExitCode::from(2);
    }

    match cli.command {
        Command::Describe { json } => {
            let description = describe(build, &modules);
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
        ) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                tracing::error!(%error, %addr, "could not serve");
                ExitCode::FAILURE
            }
        },
    }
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

/// `skali admin audit --as <email>`: the audit log as JSON, for an admin.
async fn admin_audit(
    database_url: Option<&str>,
    acting: &str,
    filter: auth::audit::Filter,
    modules: &[Module],
) -> Result<String, String> {
    database::ensure_migrated(database_url, modules).await?;
    let pool = database::pool(database_url).await?;
    let principal = match auth::store::find_user_id(&pool, acting)
        .await
        .map_err(|error| error.to_string())?
    {
        Some(user) => auth::store::load_principal(&pool, user)
            .await
            .map_err(|error| error.to_string())?
            .map_or(auth::Principal::Anonymous, auth::Principal::User),
        None => auth::Principal::Anonymous,
    };
    auth::extractor::authorize(&principal, http::RouteRule::Admin)
        .map_err(|_| format!("{acting} is not an admin"))?;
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

fn serve(
    addr: SocketAddr,
    database_url: Option<String>,
    public_url: Option<String>,
    environment: config::Environment,
    client_ip_header: Option<axum::http::HeaderName>,
    bootstrap_admin_email: Option<String>,
    modules: Vec<Module>,
) -> Result<(), Box<dyn std::error::Error>> {
    let public_url = public_url
        .ok_or("SKALI_PUBLIC_URL is not set; it must be the address of the deployment")?;
    let config = config::Config {
        public_url,
        environment,
        client_ip_header,
    };
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    runtime.block_on(async move {
        database::ensure_migrated(database_url.as_deref(), &modules).await?;
        let pool = database::pool(database_url.as_deref()).await?;
        if let Some(email) = bootstrap_admin_email {
            if let Some(link) =
                auth::admin::bootstrap(&pool, &email, &config.public_url, chrono::Utc::now())
                    .await?
            {
                tracing::warn!(link = %link, "first admin setup link");
            }
        }
        let listener = tokio::net::TcpListener::bind(addr).await?;
        tracing::info!(%addr, environment = ?config.environment, tiles = modules.iter().map(|m| m.tiles.len()).sum::<usize>(), "serving");
        let state = http::AppState {
            modules: std::sync::Arc::new(modules),
            pool,
            config,
        };
        axum::serve(
            listener,
            http::router(state).into_make_service_with_connect_info::<SocketAddr>(),
        )
            .with_graceful_shutdown(async {
                let _ = tokio::signal::ctrl_c().await;
            })
            .await?;
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn exit_of(args: &[&str]) -> String {
        let cli = Cli::try_parse_from(args).expect("arguments parse");
        format!("{:?}", execute(cli, Build { variant: "test" }, Vec::new()))
    }

    #[test]
    fn describe_works_without_a_database_url() {
        // describe takes no database URL and never connects
        let success = format!("{:?}", ExitCode::SUCCESS);
        assert_eq!(exit_of(&["skali", "describe"]), success);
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
        let pool = database::pool(Some(&db.url())).await.unwrap();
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
}
