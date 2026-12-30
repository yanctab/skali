//! The sync: reads the team list and the teams' pages and stores what they
//! say, one sync at a time.

use skali_module_api::serde_json::json;
use skali_module_api::sqlx::PgPool;
use skali_module_api::{AuditError, Ctx, UserId};
use url::Url;

use crate::changes::{self, Changes, Failed};
use crate::source::Source;
use crate::{coaches, fetching, list, page, repo, run};

/// Why a sync does not start.
pub enum NotStarted {
    AlreadyRunning,
    /// What else stands in the way, for a reader.
    Refused(String),
}

impl NotStarted {
    pub fn said(self) -> String {
        match self {
            NotStarted::AlreadyRunning => "a sync is already running".to_string(),
            NotStarted::Refused(why) => why,
        }
    }
}

/// What a sync holds while it is going: only one that stores is recorded.
enum Held {
    DryRun(run::Lock),
    Run(run::Going),
}

/// A sync that has started.
pub struct Started {
    source: Source,
    address: Url,
    held: Held,
}

fn refused(why: &str) -> NotStarted {
    NotStarted::Refused(why.to_string())
}

/// Starts a sync, as started by `by`. A dry run stores nothing, its run
/// neither.
pub async fn start(db: &PgPool, by: Option<UserId>, dry_run: bool) -> Result<Started, NotStarted> {
    let lock = run::lock(db)
        .await
        .map_err(|_| refused("could not take the lock of the sync"))?
        .ok_or(NotStarted::AlreadyRunning)?;
    let source = repo::load(db)
        .await
        .map_err(|_| refused("could not read the source"))?
        .ok_or_else(|| refused("set up the Svenskalag source first"))?;
    let address = Url::parse(&source.address).map_err(|_| refused("the address is not valid"))?;
    let held = match dry_run {
        true => Held::DryRun(lock),
        false => Held::Run(
            run::record(db, lock, by)
                .await
                .map_err(|_| refused("could not record the run"))?,
        ),
    };
    Ok(Started {
        source,
        address,
        held,
    })
}

impl Started {
    /// The id of the run; a dry run has none.
    pub fn run_id(&self) -> Option<i64> {
        match &self.held {
            Held::DryRun(_) => None,
            Held::Run(going) => Some(going.id()),
        }
    }

    /// Puts the start in the audit log, a dry run's not. For before `go`: a
    /// sync that cannot be audited does not set out.
    pub async fn audit(&self, ctx: &Ctx) -> Result<(), AuditError> {
        let Some(id) = self.run_id() else {
            return Ok(());
        };
        let target = id.to_string();
        ctx.audit(
            "teams.sync.started",
            Some(("run", &target)),
            json!({ "run": id }),
        )
        .await
    }

    /// Reads the team list and stores its teams, or for a dry run only tells
    /// what that would change.
    pub async fn go(self, db: &PgPool) -> Result<Changes, String> {
        let run = self.run_id();
        let result = read(db, &self.source, &self.address, run).await;
        match self.held {
            Held::DryRun(lock) => lock
                .release()
                .await
                .map_err(|_| "could not give up the lock of the sync")?,
            Held::Run(going) => {
                going
                    .finish(db, result.as_ref().map_err(String::as_str))
                    .await
                    .map_err(|_| "could not record the run")?;
            }
        }
        result
    }
}

async fn read(
    db: &PgPool,
    source: &Source,
    address: &Url,
    run: Option<i64>,
) -> Result<Changes, String> {
    let (html, mut site) = fetching::list_page(source, address).await?;
    let listed = list::teams(&html, &site.found);
    // A changed page layout must not look like a club without teams
    if listed.is_empty() {
        return Err("there are no teams on the list".to_string());
    }
    let stored = repo::crawled(db)
        .await
        .map_err(|_| "could not read the teams")?;
    // What an admin removed is left out: its page is not fetched
    let listed: Vec<_> = listed
        .into_iter()
        .filter(|team| !stored.get(&team.path).is_some_and(|team| team.removed))
        .collect();
    let mut changes = changes::between(&listed, &stored);
    let coached = repo::coached(db)
        .await
        .map_err(|_| "could not read the coaches")?;
    let practised = repo::practised(db)
        .await
        .map_err(|_| "could not read the practices")?;
    let mut pages = Vec::new();
    for (read_so_far, team) in listed.iter().enumerate() {
        if let Some(run) = run {
            let left = listed.len() - read_so_far - 1;
            run::progress(db, run, read_so_far, left, Some(&team.path))
                .await
                .map_err(|_| "could not record the run")?;
        }
        match site.team_page(&team.path).await {
            Ok(html) => {
                let blocks = page::introduction(&html);
                let read = coaches::read(&blocks, &source.coach_headings, &source.other_headings);
                changes.read(team, &read, &coached, &practised);
                pages.push(Some(read));
            }
            Err(why) => {
                changes.failed.push(Failed {
                    name: team.name.clone(),
                    path: team.path.clone(),
                    why,
                });
                pages.push(None);
            }
        }
    }
    changes.renamed(&listed, &pages, &coached);
    match run {
        Some(run) => {
            run::progress(db, run, listed.len(), 0, None)
                .await
                .map_err(|_| "could not record the run")?;
            repo::store(db, run, &listed, &pages, &changes)
                .await
                .map_err(|_| "could not store the teams")?;
        }
        // What storing would leave, for the coaches without a user
        None => {
            let teams = repo::all(db)
                .await
                .map_err(|_| "could not read the coaches")?;
            changes.coaches_after = changes::after(&listed, &pages, teams);
        }
    }
    Ok(changes)
}
