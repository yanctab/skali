//! Fetching pages of the source into the library.

use std::time::Duration;

use skali_module_api::sqlx::PgPool;
use url::{Position, Url};

use crate::store::{self, Outcome, Page};
use crate::{extract, fetch, repo, robots};

#[cfg(test)]
#[path = "../tests/support/site.rs"]
#[allow(dead_code)]
mod site;

/// The address of a path such as `/sida/1` on the source's site; never one
/// of another site.
fn address(start: &Url, path: &str) -> Option<Url> {
    let mut url = start.join(path).ok()?;
    url.set_fragment(None);
    (path.starts_with('/') && url.origin() == start.origin()).then_some(url)
}

/// Fetches these paths, one at a time with the source's pause before each,
/// and tells `progress` how each one went. Nothing is fetched when a path is none of the site's or robots.txt cannot
/// be read.
pub async fn pages(
    db: &PgPool,
    paths: &[String],
    mut progress: impl FnMut(&str),
) -> Result<String, String> {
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
    for (number, url) in (1..).zip(&urls) {
        let mut told = |went: &str| {
            let path = &url[Position::BeforePath..Position::AfterQuery];
            progress(&format!("[{number}/{}] {path}: {went}", urls.len()));
        };
        let path = &url[Position::BeforePath..Position::AfterQuery];
        if !robots.allows(path) {
            told("left out by robots.txt");
            continue;
        }
        tokio::time::sleep(Duration::from_millis(source.pause_ms.into())).await;
        let html = fetch::fetch(&client, url)
            .await
            .map_err(|error| format!("{path}: {error}"))?;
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
        let (count, went) = match stored {
            Outcome::New => (&mut new, "new"),
            Outcome::Changed => (&mut changed, "changed"),
            Outcome::Unchanged => (&mut unchanged, "unchanged"),
        };
        *count += 1;
        told(went);
    }
    Ok(format!(
        "{new} new, {changed} changed, {unchanged} unchanged"
    ))
}

#[cfg(test)]
mod tests {
    use skali_testing::{json, run, TestApp};

    use super::site::Site;
    use super::*;

    #[test]
    fn each_page_of_a_crawl_is_told_as_it_is_done() {
        run(async {
            let site = Site::start().await;
            site.serve("/robots.txt", 200, "User-agent: *\nDisallow: /closed");
            site.serve("/sida/1", 200, "<div id=\"contentContainer\">Open</div>");
            let app = TestApp::new(crate::module()).await;
            let admin = app.admin().await;
            let mut source = app.get(&admin, "/admin/source/defaults").await.body;
            source["start_url"] = json!(site.address);
            source["pause_ms"] = json!(0);
            app.send(&admin, "PUT", "/admin/source", source).await;
            let mut told = Vec::new();
            let paths = ["/sida/1".to_string(), "/closed".to_string()];
            pages(app.db(), &paths, |line| told.push(line.to_string()))
                .await
                .unwrap();
            assert_eq!(
                told,
                [
                    "[1/2] /sida/1: new",
                    "[2/2] /closed: left out by robots.txt"
                ]
            );
        });
    }
}
