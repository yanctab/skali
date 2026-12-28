//! The commands of the modules: `skali <module-id> ...`. A command gets the
//! context a route gets, for the user given with `--as`.

use clap::{Arg, ArgMatches};
use skali_module_api::{Module, Refused};

use crate::auth::{store, Principal};
use crate::http::{context, AppState, NoContext};

/// `skali <module-id>` with the module's commands, or none when it has none.
pub(crate) fn subcommand(module: &Module) -> Option<clap::Command> {
    if module.commands.is_empty() {
        return None;
    }
    let acting = Arg::new("as")
        .long("as")
        .value_name("EMAIL")
        .global(true)
        .help("The user the command runs as, by email; required");
    let database_url = Arg::new("database_url")
        .long("database-url")
        .env("SKALI_DATABASE_URL")
        .global(true)
        .help("The Postgres to use; it must be migrated already");
    let command = clap::Command::new(module.id.clone())
        .about(format!("Commands of the {} module", module.id))
        .arg(acting)
        .arg(database_url)
        .subcommand_required(true)
        .arg_required_else_help(true)
        .subcommands(module.commands.iter().map(|command| command.clap.clone()));
    Some(command)
}

/// The account a command line acts as with `--as`: an active one.
pub(crate) async fn account(pool: &sqlx::PgPool, email: &str) -> Result<Principal, String> {
    let inactive = || format!("{email} is not an active account");
    let user = store::find_user_id(pool, email)
        .await
        .map_err(|error| error.to_string())?
        .ok_or_else(inactive)?;
    store::load_principal(pool, user)
        .await
        .map_err(|error| error.to_string())?
        .map(Principal::User)
        .ok_or_else(inactive)
}

/// Runs the command `matches` (those of `skali <module-id>`) picked, as the
/// user with the email `acting`.
pub(crate) async fn run(
    state: AppState,
    module_id: &str,
    acting: &str,
    matches: &ArgMatches,
) -> Result<String, String> {
    let (name, matches) = matches.subcommand().ok_or("no command given")?;
    let command = state
        .modules
        .iter()
        .filter(|module| module.id == module_id)
        .flat_map(|module| &module.commands)
        .find(|command| command.name() == name)
        .ok_or_else(|| format!("{module_id} has no command '{name}'"))?
        .clone();
    let principal = account(&state.pool, acting).await?;
    let permission = command.permission.as_str();
    let ctx = context(state, principal, module_id.to_string(), permission, None)
        .await
        .map_err(|error| {
            let called = format!("`{module_id} {name}`");
            match error {
                NoContext::Refused(error) if error.refused() == Refused::NotFound => {
                    format!("{called} is not there: its tile is turned off")
                }
                NoContext::Refused(_) => {
                    format!("{acting} may not run {called}: it takes {module_id}.{permission}")
                }
                NoContext::Unread(setting, error) => {
                    format!("could not read the {setting}: {error}")
                }
            }
        })?;
    command.run(ctx, matches.clone()).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testdb::TestDb;
    use crate::{run_from, Build};
    use skali_module_api::{Command, Permission, Rule, Tile};
    use std::process::ExitCode;

    fn notes() -> Module {
        with_a_command("notes")
    }

    /// A well formed module with one command, whatever its id.
    fn with_a_command(id: &str) -> Module {
        Module::new(id)
            .tile(Tile::new("notes").available_with(format!("{id}.read")))
            .permissions([Permission::new("read", Rule::LoggedIn)])
            .commands([Command::new(
                clap::Command::new("show"),
                "read",
                |_, _| async { Ok(String::new()) },
            )])
    }

    /// The exit code of `skali notes show <args>` on the database at `url`.
    fn show(url: &str, args: &[&str]) -> String {
        let build = Build {
            variant: "test",
            panel: br#"{"name": "Example Club"}"#,
            panel_file: "/repo/panel-test.json",
        };
        let line = [&["skali", "notes", "show", "--database-url", url][..], args].concat();
        format!("{:?}", run_from(line, |_| None, build, vec![notes()]))
    }

    #[test]
    fn a_module_named_as_a_platform_command_is_refused_before_clap_gets_it() {
        let build = Build {
            variant: "test",
            panel: br#"{"name": "Example Club"}"#,
            panel_file: "/repo/panel-test.json",
        };
        let modules = vec![with_a_command("serve")];
        let code = run_from(["skali", "describe"], |_| None, build, modules);
        assert_eq!(format!("{code:?}"), format!("{:?}", ExitCode::from(2)));
    }

    #[test]
    fn a_command_needs_as_with_the_email_of_an_active_account() {
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let db = runtime.block_on(async {
            let db = TestDb::new().await;
            crate::database::migrate_command(Some(&db.url()), &[notes()])
                .await
                .unwrap();
            let pool = db.pool().await;
            for email in ["ann@club.example", "cy@club.example"] {
                let user = store::create_or_get_user(&pool, email, None).await.unwrap();
                store::set_admin(&pool, user).await.unwrap();
                if email.starts_with("cy") {
                    store::set_status(&pool, user, store::Status::Disabled)
                        .await
                        .unwrap();
                }
            }
            db
        });
        let url = db.url();
        let success = format!("{:?}", ExitCode::SUCCESS);
        let failure = format!("{:?}", ExitCode::FAILURE);
        assert_eq!(
            (
                show(&url, &["--as", "ann@club.example"]),
                show(&url, &[]),
                show(&url, &["--as", "cy@club.example"]),
            ),
            (success, failure.clone(), failure)
        );
        // Dropped on a runtime, which dropping the database needs
        runtime.block_on(async { drop(db) });
    }
}
