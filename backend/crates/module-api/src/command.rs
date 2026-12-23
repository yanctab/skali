//! The commands a module adds to the program: `skali <module-id> ...`.

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use clap::ArgMatches;

use crate::Ctx;

/// What a command ends with: the text for stdout, or why it failed.
pub type CommandResult = Result<String, String>;

type Handler =
    dyn Fn(Ctx, ArgMatches) -> Pin<Box<dyn Future<Output = CommandResult> + Send>> + Send + Sync;

/// One command of a module. It cannot be made without the permission that
/// guards it; skali checks that permission before the command runs.
///
/// The name and arguments are a clap command, which may have subcommands of
/// its own: the one permission covers them all, and the command checks
/// further actions with [`Ctx::authorize`]. `--as` and `--database-url`
/// are skali's; a command does not declare them.
#[derive(Clone)]
pub struct Command {
    /// The command as clap takes it.
    pub clap: clap::Command,
    /// One of the module's own actions, named without the module id.
    pub permission: String,
    handler: Arc<Handler>,
}

impl Command {
    /// `handler` gets the context of the user the command runs as, and the
    /// matches of `clap`.
    pub fn new<H, F>(clap: clap::Command, permission: impl Into<String>, handler: H) -> Self
    where
        H: Fn(Ctx, ArgMatches) -> F + Send + Sync + 'static,
        F: Future<Output = CommandResult> + Send + 'static,
    {
        Command {
            clap,
            permission: permission.into(),
            handler: Arc::new(move |ctx, matches| Box::pin(handler(ctx, matches))),
        }
    }

    /// The name it is called by, after the module id.
    pub fn name(&self) -> &str {
        self.clap.get_name()
    }

    /// Runs the handler, for skali to call once the permission holds.
    pub async fn run(&self, ctx: Ctx, matches: ArgMatches) -> CommandResult {
        (self.handler)(ctx, matches).await
    }
}

impl std::fmt::Debug for Command {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Command")
            .field("name", &self.name())
            .field("permission", &self.permission)
            .finish_non_exhaustive()
    }
}

/// Two commands are the same when they declare the same name and
/// permission; handlers cannot be compared.
impl PartialEq for Command {
    fn eq(&self, other: &Self) -> bool {
        (self.name(), &self.permission) == (other.name(), &other.permission)
    }
}

impl Eq for Command {}
