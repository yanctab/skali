//! Fetching pages of the source into the library.

use std::time::Duration;

use skali_module_api::sqlx::PgPool;
use url::{Position, Url};

use crate::store::{self, Outcome, Page};
use crate::{extract, fetch, repo, robots};

/// The address of a path such as `/sida/1` on the source's site; never one
/// of another site.
fn address(start: &Url, path: &str) -> Option<Url> {
    let mut url = start.join(path).ok()?;
    url.set_fragment(None);
    (path.starts_with('/') && url.origin() == start.origin()).then_some(url)
}

/// Fetches these paths, one at a time with the source's pause before each.
/// Nothing is fetched when a path is none of the site's or robots.txt cannot
/// be read.
pub async fn pages(db: &PgPool, paths: &[String]) -> Result<String, String> {
    let source = repo::load(db)
        .await
        .map_err(|_| "could not read the source")?
        .ok_or("set up the Svenskalag source first")?;
    let start = Url::parse(&source.start_url).map_err(|_| "the start address is not valid")?;
    let urls = paths
        .iter()
        .map(|path| {
            address(&start, path).ok_or_else(|| format!("write a path like /sida/1, not {path}"))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let client = fetch::client(&source.user_agent)?;
    let robots_url = start
        .join("/robots.txt")
        .map_err(|_| "the start address is not valid")?;
    let robots = fetch::fetch(&client, &robots_url)
        .await
        .map_err(|error| format!("could not read robots.txt, nothing is fetched: {error}"))?;
    let robots = robots::parse(&robots);
    let (mut new, mut changed, mut unchanged) = (0, 0, 0);
    for url in &urls {
        let path = &url[Position::BeforePath..Position::AfterQuery];
        if !robots.allows(path) {
            continue;
        }
        tokio::time::sleep(Duration::from_millis(source.pause_ms.into())).await;
        let html = fetch::fetch(&client, url).await?;
        let extracted = extract::extract(&html, url, &source)
            .ok_or_else(|| format!("{path} has no element with id {}", source.content_id))?;
        let page = Page {
            path,
            url: url.as_str(),
            title: &extracted.title,
            markdown: &extracted.markdown,
        };
        let stored = store::store(db, &page)
            .await
            .map_err(|_| format!("could not store {path}"))?;
        match stored {
            Outcome::New => new += 1,
            Outcome::Changed => changed += 1,
            Outcome::Unchanged => unchanged += 1,
        }
    }
    Ok(format!(
        "{new} new, {changed} changed, {unchanged} unchanged"
    ))
}
