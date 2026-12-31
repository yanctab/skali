//! The commands of the `teams` module: `skali teams ...`.

use skali_module_api::clap::{Arg, ArgAction, ArgMatches, Command};
use skali_module_api::serde_json;
use skali_module_api::{CommandResult, Ctx};

use crate::changes::{self, Changes, CoachOf, Kind, Named, Page};
use crate::links::Why;
use crate::practices::{self, Practice};
use crate::{links, repo, sync};

/// `skali teams sync`.
pub fn sync_command() -> Command {
    Command::new("sync")
        .about("Import the teams on the club's team list, with their coaches and practices")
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
    started
        .audit(&ctx)
        .await
        .map_err(|_| "could not write to the audit log, so nothing was synced")?;
    let mut changes = started.go(&ctx).await?;
    changes.without_user = without_user(&ctx, &mut changes, dry_run).await?;
    if matches.get_flag("json") {
        return serde_json::to_string(&changes).map_err(|error| error.to_string());
    }
    Ok(match dry_run {
        true => planned(&changes),
        false => {
            let numbers = format!("{} added, {} updated", changes.added, changes.updated);
            let lines = [numbers]
                .into_iter()
                .chain(links(&changes, "linked"))
                .chain(moved(&changes, "delisted", "back on the list"))
                .chain(notes(&changes));
            lines.collect::<Vec<_>>().join("\n")
        }
    })
}

/// The coaches of the active teams that are linked to no user: after the
/// sync, or for a dry run as it would leave them.
async fn without_user(
    ctx: &Ctx,
    changes: &mut Changes,
    dry_run: bool,
) -> Result<Vec<CoachOf>, String> {
    let why = match dry_run {
        true => "the coaches without a user could not be read",
        false => "the teams are synced, but the coaches without a user could not be read",
    };
    let coaches = match dry_run {
        true => std::mem::take(&mut changes.coaches_after),
        false => changes::linked(repo::all(ctx.db()).await.map_err(|_| why)?),
    };
    let users = links::users(ctx).await.map_err(|_| why)?;
    Ok(changes::without_user(coaches, |id| users.contains_key(&id)))
}

/// The coaches that are linked, or would be.
fn links<'a>(changes: &'a Changes, what: &'a str) -> impl Iterator<Item = String> + 'a {
    let linked = changes.linked.iter();
    linked.map(move |one| format!("{what}: {} {}", one.team, one.coach))
}

/// The teams that left the list and those that are on it again.
fn moved<'a>(
    changes: &'a Changes,
    delisted: &'a str,
    returned: &'a str,
) -> impl Iterator<Item = String> + 'a {
    let line = |what: &'a str| move |team: &Named| format!("{what}: {} {}", team.name, team.path);
    let gone = changes.delisted.iter().map(line(delisted));
    gone.chain(changes.returned.iter().map(line(returned)))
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
    let without_user = changes
        .without_user
        .iter()
        .map(|one| format!("coach without user: {} {}", one.team, one.coach));
    let not_linked = changes.not_linked.iter().map(|one| {
        let why = match one.why {
            Why::NoUser => "no user has the name",
            Why::SeveralUsers => "several users have the name",
        };
        format!("not linked: {} {}: {why}", one.team, one.coach)
    });
    failed
        .chain(lost)
        .chain(lost_practices)
        .chain(without)
        .chain(unread)
        .chain(not_linked)
        .chain(without_user)
        .collect()
}

/// The coaches and practices on a team's page, a line each.
fn on_page(page: &Page) -> impl Iterator<Item = String> + '_ {
    let (name, path) = (&page.name, &page.path);
    let coaches = page
        .coaches
        .iter()
        .map(move |coach| format!("coach: {name} {path}: {} ({})", coach.name, coach.role));
    let practices = page
        .practices
        .iter()
        .map(move |practice| format!("practice: {name} {path}: {}", written(practice)));
    coaches.chain(practices)
}

/// A practice as `Monday 17:00-18:30, Example Hall (outdoors)`.
fn written(practice: &Practice) -> String {
    let Practice {
        weekday,
        starts_at,
        ends_at,
        venue,
        note,
    } = practice;
    let mut written = format!("{} {starts_at}-{ends_at}", practices::day_name(*weekday));
    if !venue.is_empty() {
        written = format!("{written}, {venue}");
    }
    if !note.is_empty() {
        written = format!("{written} ({note})");
    }
    written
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
    let found = changes.pages.iter().flat_map(on_page);
    let lines = teams
        .chain(links(changes, "would link"))
        .chain(moved(changes, "would delist", "would bring back"))
        .chain(found)
        .chain(notes(changes))
        .chain([numbers]);
    lines.collect::<Vec<_>>().join("\n")
}
