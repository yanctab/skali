//! The commands of the modules: `skali <module-id> ...`. A command gets the
//! context a route gets, for the user given with `--as`.

use clap::{Arg, ArgMatches};
use skali_module_api::Module;

use crate::auth::{store, Principal};
use crate::http::{context, AppState};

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
    let principal = match store::find_user_id(&state.pool, acting)
        .await
        .map_err(|error| error.to_string())?
    {
        Some(user) => store::load_principal(&state.pool, user)
            .await
            .map_err(|error| error.to_string())?
            .map_or(Principal::Anonymous, Principal::User),
        None => Principal::Anonymous,
    };
    let ctx = context(state, principal, module_id.to_string());
    command.run(ctx, matches.clone()).await
}
