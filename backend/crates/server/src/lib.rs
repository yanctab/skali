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
pub use http::router;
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
    },
    /// Apply the pending migrations of the platform and of every tile
    Migrate {
        /// The Postgres to migrate
        #[arg(long, env = "SKALI_DATABASE_URL")]
        database_url: Option<String>,
    },
    /// Print what this build contains: variant, tiles, permissions
    Describe {
        /// Machine-readable output
        #[arg(long)]
        json: bool,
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
        Command::Migrate { database_url } => {
            match block_on(database::migrate_command(database_url.as_deref(), &modules)) {
                Ok(()) => ExitCode::SUCCESS,
                Err(error) => {
                    tracing::error!(%error, "could not migrate");
                    ExitCode::FAILURE
                }
            }
        }
        Command::Serve { addr, database_url } => match serve(addr, database_url, modules) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                tracing::error!(%error, %addr, "could not serve");
                ExitCode::FAILURE
            }
        },
    }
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
    modules: Vec<Module>,
) -> Result<(), Box<dyn std::error::Error>> {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    runtime.block_on(async move {
        database::ensure_migrated(database_url.as_deref(), &modules).await?;
        let listener = tokio::net::TcpListener::bind(addr).await?;
        tracing::info!(%addr, tiles = modules.iter().map(|m| m.tiles.len()).sum::<usize>(), "serving");
        axum::serve(listener, router(modules))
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
    fn migrate_exits_non_zero_when_the_migrator_cannot_run() {
        let failure = format!("{:?}", ExitCode::FAILURE);
        let url = "postgres://nobody@127.0.0.1:1/none";
        assert_eq!(
            exit_of(&["skali", "migrate", "--database-url", url]),
            failure
        );
    }
}
