//! The sync: reads the team list and the teams' pages and stores what they
//! say, one sync at a time.

use skali_module_api::sqlx::PgPool;
use skali_module_api::UserId;
use url::Url;

use crate::changes::{self, Changes};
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
    /// Reads the team list and stores its teams, or for a dry run only tells
    /// what that would change.
    pub async fn go(self, db: &PgPool) -> Result<Changes, String> {
        let dry_run = matches!(self.held, Held::DryRun(_));
        let result = read(db, &self.source, &self.address, dry_run).await;
        match self.held {
            Held::DryRun(lock) => lock
                .release()
                .await
                .map_err(|_| "could not give up the lock of the sync")?,
            Held::Run(going) => {
                let counts = match &result {
                    Ok(changes) => Ok((changes.added, changes.updated)),
                    Err(why) => Err(why.as_str()),
                };
                going
                    .finish(db, counts)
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
    dry_run: bool,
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
    let changes = changes::between(&listed, &stored);
    let mut pages = Vec::new();
    for team in &listed {
        let page = site.team_page(&team.path).await;
        pages.push(page.ok().map(|html| {
            let blocks = page::introduction(&html);
            coaches::read(&blocks, &source.coach_headings, &source.other_headings)
        }));
    }
    if !dry_run {
        repo::store(db, &listed, &pages)
            .await
            .map_err(|_| "could not store the teams")?;
    }
    Ok(changes)
}
