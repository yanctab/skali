//! The commands of the `teams` module: `skali teams ...`.

use skali_module_api::clap::{Arg, ArgAction, ArgMatches, Command};
use skali_module_api::serde_json::{self, json};
use skali_module_api::{CommandResult, Ctx};

use crate::changes::{Changes, Kind};
use crate::sync;

/// `skali teams sync`.
pub fn sync_command() -> Command {
    Command::new("sync")
        .about("Import the teams on the club's team list, with their coaches")
        .arg(flag("dry-run", "Only print what would change"))
        .arg(flag("json", "Print the result as JSON"))
}

fn flag(name: &'static str, help: &'static str) -> Arg {
    Arg::new(name)
        .long(name)
        .action(ArgAction::SetTrue)
        .help(help)
}

pub async fn sync(ctx: Ctx, matches: ArgMatches) -> CommandResult {
    let dry_run = matches.get_flag("dry-run");
    let by = ctx.actor().user().map(|user| user.id);
    let started = sync::start(ctx.db(), by, dry_run)
        .await
        .map_err(sync::NotStarted::said)?;
    let changes = started.go(ctx.db()).await?;
    if !dry_run {
        let numbers = json!({ "added": changes.added, "updated": changes.updated });
        ctx.audit("teams.sync.run", None, numbers)
            .await
            .map_err(|_| "the teams are stored, but not in the audit log")?;
    }
    if matches.get_flag("json") {
        return serde_json::to_string(&changes).map_err(|error| error.to_string());
    }
    Ok(match dry_run {
        true => planned(&changes),
        false => {
            let numbers = format!("{} added, {} updated", changes.added, changes.updated);
            let lines = [numbers].into_iter().chain(notes(&changes));
            lines.collect::<Vec<_>>().join("\n")
        }
    })
}

/// What there is to tell about the teams' pages.
fn notes(changes: &Changes) -> Vec<String> {
    let failed = changes
        .failed
        .iter()
        .map(|page| format!("failed: {} {}: {}", page.name, page.path, page.why));
    let lost = changes
        .lost_coaches
        .iter()
        .map(|team| format!("had coaches, now none: {} {}", team.name, team.path));
    let lost_practices = changes
        .lost_practices
        .iter()
        .map(|team| format!("had practices, now none: {} {}", team.name, team.path));
    let without = changes
        .without_coaches
        .iter()
        .map(|team| format!("without coaches: {} {}", team.name, team.path));
    let unread = changes.pages.iter().flat_map(|page| {
        page.unread
            .iter()
            .map(|line| format!("unread: {} {}: {line}", page.name, page.path))
    });
    failed
        .chain(lost)
        .chain(lost_practices)
        .chain(without)
        .chain(unread)
        .collect()
}

/// What a dry run prints: each team that would change, and the numbers.
fn planned(changes: &Changes) -> String {
    let teams = changes.teams.iter().map(|team| {
        let what = match team.change {
            Kind::Added => "add",
            Kind::Updated => "update",
        };
        let group = match team.group.as_str() {
            "" => String::new(),
            group => format!(" ({group})"),
        };
        format!("would {what}: {}{group} {}", team.name, team.path)
    });
    let numbers = format!(
        "{} would be added, {} updated",
        changes.added, changes.updated
    );
    let coaches = changes.pages.iter().flat_map(|page| {
        page.coaches.iter().map(|coach| {
            let (name, path) = (&page.name, &page.path);
            format!("coach: {name} {path}: {} ({})", coach.name, coach.role)
        })
    });
    let lines = teams.chain(coaches).chain(notes(changes)).chain([numbers]);
    lines.collect::<Vec<_>>().join("\n")
}
