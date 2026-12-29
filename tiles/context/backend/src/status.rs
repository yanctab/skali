//! How the library stands.

use chrono::{DateTime, Utc};
use skali_module_api::serde::Serialize;
use skali_module_api::sqlx::PgPool;

use crate::run::{self, Run};
use crate::{due, repo, store};

#[derive(Debug, Serialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Status {
    pub last_run: Option<Run>,
    /// In the source's order; none before there is a source.
    pub sections: Vec<SectionStatus>,
}

/// The pages of the library in one section.
#[derive(Debug, Serialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct SectionStatus {
    pub name: String,
    pub pages: u32,
    /// When the page that was fetched longest ago was fetched.
    pub oldest_fetch: Option<DateTime<Utc>>,
    /// The pages a crawl starting now would fetch again.
    pub due: u32,
}

pub async fn status(db: &PgPool) -> Result<Status, String> {
    let history = run::history(db)
        .await
        .map_err(|_| "could not read the runs")?;
    let source = repo::load(db)
        .await
        .map_err(|_| "could not read the source")?;
    let known = store::known(db)
        .await
        .map_err(|_| "could not read the library")?;
    let now = Utc::now();
    let mut sections = Vec::new();
    for section in source.iter().flat_map(|source| &source.sections) {
        let mut status = SectionStatus {
            name: section.name.clone(),
            pages: 0,
            oldest_fetch: None,
            due: 0,
        };
        // A page's section is found as a crawl finds it, by the settings as
        // they are now
        let pages = known.iter().filter(|(path, page)| {
            page.held
                && source.as_ref().is_some_and(|source| {
                    !due::excluded(path, source)
                        && due::section_of(path, source)
                            .is_some_and(|found| found.name == section.name)
                })
        });
        for (_, page) in pages {
            status.pages += 1;
            status.oldest_fetch = status.oldest_fetch.into_iter().chain([page.fetched]).min();
            let fetched = source.as_ref().and_then(|source| page.fetched_from(source));
            status.due += u32::from(due::due(fetched, section.interval, now, false));
        }
        sections.push(status);
    }
    Ok(Status {
        last_run: history.into_iter().next(),
        sections,
    })
}
