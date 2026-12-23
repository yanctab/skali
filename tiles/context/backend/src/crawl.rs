//! Fetching pages of the source into the library.

use std::collections::{HashSet, VecDeque};
use std::time::Duration;

use skali_module_api::sqlx::PgPool;
use url::Url;

use crate::store::{self, Outcome, Page};
use crate::source::Source;
use crate::{due, extract, fetch, links, repo, robots};

#[cfg(test)]
#[path = "../tests/support/site.rs"]
#[allow(dead_code)]
mod site;

/// The path and address of a path such as `/sida/1` that was asked for;
/// never one of another site.
fn asked(path: &str, start: &Url, source: &Source) -> Result<String, String> {
    path.starts_with('/')
        .then(|| links::normalise(path, start, source))
        .flatten()
        .ok_or_else(|| format!("write a path like /sida/1, not {path}"))
}

/// What a run did.
#[derive(Debug, Default)]
pub struct Counts {
    pub new: u32,
    pub changed: u32,
    pub unchanged: u32,
    /// The pages that could not be fetched or read, and why.
    pub errors: Vec<String>,
}

/// Which pages a run is about.
pub struct Options {
    /// These pages only, or else the whole site.
    pub pages: Vec<String>,
}

/// The pages still to be looked at, each only once.
#[derive(Default)]
struct Queue {
    paths: VecDeque<String>,
    seen: HashSet<String>,
}

impl Queue {
    fn add(&mut self, path: String) {
        if self.seen.insert(path.clone()) {
            self.paths.push_back(path);
        }
    }
}

/// Fetches pages one at a time with the source's pause before each, and
/// tells `progress` how each one went. A whole crawl starts at `/` and
/// follows the links it finds. Nothing is fetched when a path is none of the
/// site's or robots.txt cannot be read.
pub async fn crawl(
    db: &PgPool,
    options: &Options,
    mut progress: impl FnMut(&str),
) -> Result<Counts, String> {
    let source = repo::load(db)
        .await
        .map_err(|_| "could not read the source")?
        .ok_or("set up the Svenskalag source first")?;
    let start = Url::parse(&source.start_url).map_err(|_| "the start address is not valid")?;
    let named = !options.pages.is_empty();
    let mut queue = Queue::default();
    for path in &options.pages {
        queue.add(asked(path, &start, &source)?);
    }
    if !named {
        queue.add("/".to_string());
    }
    let client = fetch::client(&source.user_agent)?;
    let robots_url = start
        .join("/robots.txt")
        .map_err(|_| "the start address is not valid")?;
    let robots = fetch::fetch(&client, &robots_url)
        .await
        .map_err(|error| format!("could not read robots.txt, nothing is fetched: {error}"))?;
    let robots = robots::parse(&robots);
    let mut counts = Counts::default();
    let mut told = 0;
    while let Some(path) = queue.paths.pop_front() {
        let mut tell = |left: usize, went: &str| {
            told += 1;
            progress(&format!("[{told}/{}] {path}: {went}", told + left));
        };
        let left_out = if !robots.allows(&path) {
            Some("left out by robots.txt")
        } else if due::excluded(&path, &source) {
            Some("left out by the excludes")
        } else if due::section_of(&path, &source).is_none() {
            Some("in no section")
        } else {
            None
        };
        if let Some(why) = left_out {
            // Of a whole site only what is fetched is worth telling
            if named {
                tell(queue.paths.len(), why);
            }
            continue;
        }
        let url = start
            .join(&path)
            .map_err(|_| format!("{path} is no address"))?;
        tokio::time::sleep(Duration::from_millis(source.pause_ms.into())).await;
        let html = match fetch::fetch(&client, &url).await {
            Ok(html) => html,
            Err(error) => {
                counts.errors.push(format!("{path}: {error}"));
                tell(queue.paths.len(), &error);
                continue;
            }
        };
        if !named {
            extract::links(&html)
                .iter()
                .filter_map(|href| links::normalise(href, &url, &source))
                .for_each(|found| queue.add(found));
        }
        let Some(extracted) = extract::extract(&html, &url, &source) else {
            let error = format!("no element with id {}", source.content_id);
            counts.errors.push(format!("{path}: {error}"));
            tell(queue.paths.len(), &error);
            continue;
        };
        let page = Page {
            path: &path,
            url: url.as_str(),
            title: &extracted.title,
            markdown: &extracted.markdown,
        };
        let stored = store::store(db, &page)
            .await
            .map_err(|_| format!("could not store {path}"))?;
        let (count, went) = match stored {
            Outcome::New => (&mut counts.new, "new"),
            Outcome::Changed => (&mut counts.changed, "changed"),
            Outcome::Unchanged => (&mut counts.unchanged, "unchanged"),
        };
        *count += 1;
        tell(queue.paths.len(), went);
    }
    Ok(counts)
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
            let options = Options {
                pages: paths.to_vec(),
            };
            crawl(app.db(), &options, |line| told.push(line.to_string()))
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
