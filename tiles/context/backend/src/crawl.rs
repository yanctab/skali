//! Fetching pages of the source into the library.

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::time::Duration;

use chrono::{DateTime, Utc};
use skali_crawling::fetch::{self, Answer, Client};
use skali_crawling::robots::{self, Robots};
use skali_module_api::serde::Serialize;
use skali_module_api::sqlx::{self, PgPool};
use skali_module_api::UserId;
use url::Url;

use crate::source::{Section, Source};
use crate::store::{self, Away, Known, Outcome, Page};
use crate::{due, extract, links, repo, run};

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
#[derive(Debug, Default, Serialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Counts {
    pub new: u32,
    pub changed: u32,
    pub unchanged: u32,
    /// The pages that left the library.
    pub removed: u32,
    /// The pages that could not be fetched or read, and why.
    pub errors: Vec<String>,
    /// The page limit stopped the run with pages still to fetch.
    pub limit_reached: bool,
    /// Of a dry run: the pages it would fetch.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub would_fetch: Option<Vec<Planned>>,
}

impl Counts {
    /// Whether pages failed and no page came through or left the library.
    fn only_errors(&self) -> bool {
        self.new + self.changed + self.unchanged + self.removed == 0 && !self.errors.is_empty()
    }
}

#[derive(Debug, Serialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Planned {
    pub section: String,
    pub path: String,
}

/// Which pages a run is about.
pub struct Options {
    /// These pages only, or else the whole site.
    pub pages: Vec<String>,
    /// Whether intervals are ignored. Pages that are named are fetched in
    /// any case.
    pub all: bool,
    /// The most pages to fetch, in place of the source's.
    pub max: Option<u32>,
    /// Fetch the pages of this section only.
    pub section: Option<String>,
    /// Only say what would be fetched: nothing is asked for or written.
    pub dry_run: bool,
}

/// The rules of the site; without them nothing is fetched. A redirect within
/// the site is followed, and one to another site is the site leading away, as
/// its start page then does too.
async fn robots_of(client: &Client, start: &Url, source: &Source) -> Result<Robots, String> {
    let unread = |why| format!("could not read robots.txt, nothing is fetched: {why}");
    let mut url = start
        .join("/robots.txt")
        .map_err(|_| "the start address is not valid")?;
    for _ in 0..=HOPS {
        let location = match fetch::fetch(client, &url).await.map_err(unread)? {
            Answer::Text(text) => return Ok(robots::parse(&text)),
            Answer::Gone => return Err(unread("the site has none there".to_string())),
            Answer::Moved(location) => location,
        };
        if let Some(mut away) = elsewhere(&url, &location, source) {
            away.set_path("/");
            away.set_query(None);
            return Err(leads_away(&away));
        }
        url = url
            .join(&location)
            .map_err(|_| unread("the redirect leads to no address".to_string()))?;
    }
    Err(unread("too many redirects".to_string()))
}

/// What asking for a page led to.
enum Reply {
    /// Its HTML, and the address it was found at.
    Page {
        html: String,
        url: Url,
    },
    Gone,
    /// A redirect to another page: its path and address, if it is one to
    /// crawl, and its address, if it is of another site.
    Moved(Option<(String, Url)>, Option<Url>),
}

/// The address of another website that a redirect from `url` leads to, if it
/// does.
fn elsewhere(url: &Url, location: &str, source: &Source) -> Option<Url> {
    url.join(location)
        .ok()
        .filter(|to| matches!(to.scheme(), "http" | "https") && !links::ours(to, source))
}

/// Why a run whose start page is not on the source's site fails.
fn leads_away(to: &Url) -> String {
    format!(
        "the start page leads to another site, {to}: use that as the start address, \
         or add it to the other addresses"
    )
}

/// The most redirects to the same page that are followed.
const HOPS: usize = 5;

/// Asks for the page at `path`, after the source's pause. A redirect that
/// only writes the same page otherwise, with a slash at the end for one, is
/// followed at once.
async fn ask(client: &Client, url: &Url, path: &str, source: &Source) -> Result<Reply, String> {
    let mut url = url.clone();
    for _ in 0..=HOPS {
        tokio::time::sleep(Duration::from_millis(source.pause_ms.into())).await;
        let location = match fetch::fetch(client, &url).await? {
            Answer::Text(html) => return Ok(Reply::Page { html, url }),
            Answer::Gone => return Ok(Reply::Gone),
            Answer::Moved(location) => location,
        };
        let target = links::normalise(&location, &url, source);
        if target.as_deref() != Some(path) {
            let away = elsewhere(&url, &location, source);
            return Ok(Reply::Moved(target.zip(url.join(&location).ok()), away));
        }
        url = url
            .join(&location)
            .map_err(|_| "the redirect leads to no address")?;
    }
    Err("too many redirects".to_string())
}

/// The section of a page that may be fetched, or why it may not.
fn wanted<'a>(
    path: &str,
    source: &'a Source,
    robots: &Robots,
) -> Result<&'a Section, &'static str> {
    if !robots.allows(path) {
        Err("left out by robots.txt")
    } else if due::excluded(path, source) {
        Err("left out by the excludes")
    } else {
        due::section_of(path, source).ok_or("in no section")
    }
}

/// Whether the run fetches a page of `section` that was fetched as `before`
/// says.
fn fetches(
    source: &Source,
    section: &Section,
    before: Option<&Known>,
    options: &Options,
    now: DateTime<Utc>,
) -> bool {
    let named = !options.pages.is_empty();
    options
        .section
        .as_ref()
        .is_none_or(|name| name == &section.name)
        && due::due(
            before.and_then(|page| page.fetched_from(source)),
            section.interval,
            now,
            options.all || named,
        )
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

    /// Puts a path before the others.
    fn add_next(&mut self, path: String) {
        if self.seen.insert(path.clone()) {
            self.paths.push_front(path);
        }
    }
}

/// Where the start page was last found: the address it was fetched at, or
/// that of the page it redirects to.
fn home_of(known: &BTreeMap<String, Known>, source: &Source) -> Option<Url> {
    let start_page = known.get("/")?;
    let found = match &start_page.redirect_to {
        Some(target) => known.get(target)?,
        None => start_page,
    };
    found.address(source)
}

/// What a run sets out from.
struct Plan {
    source: Source,
    start: Url,
    /// The pages that are named, if any are.
    queue: Queue,
    /// The rules of the site, or why they cannot be read, if they have been
    /// asked for already.
    robots: Option<Result<Robots, String>>,
}

async fn plan(db: &PgPool, options: &Options) -> Result<Plan, String> {
    let source = repo::load(db)
        .await
        .map_err(|_| "could not read the source")?
        .ok_or("set up the Svenskalag source first")?;
    let start = Url::parse(&source.start_url).map_err(|_| "the start address is not valid")?;
    if let Some(name) = &options.section {
        if !source.sections.iter().any(|section| &section.name == name) {
            return Err(format!("there is no section named {name}"));
        }
    }
    let mut queue = Queue::default();
    for path in &options.pages {
        queue.add(asked(path, &start, &source)?);
    }
    Ok(Plan {
        source,
        start,
        queue,
        robots: None,
    })
}

/// Why a crawl does not start.
pub enum NotStarted {
    AlreadyRunning,
    /// What else stands in the way, for a reader.
    Refused(String),
}

impl NotStarted {
    pub fn said(self) -> String {
        match self {
            NotStarted::AlreadyRunning => "a crawl is already running".to_string(),
            NotStarted::Refused(why) => why,
        }
    }
}

/// A crawl that has started: all but a dry run holds the lock of the one run
/// that may be going, and has its record.
pub struct Started {
    plan: Plan,
    run: Option<run::Going>,
}

impl Started {
    /// The id of the run's record; a dry run has none.
    pub fn run_id(&self) -> Option<i64> {
        self.run.as_ref().map(run::Going::id)
    }

    /// Fetches the pages, as `options` of the start say, and records how the
    /// run ended. The outer error is a run whose end could not be recorded;
    /// the inner one is why the run failed, which is also on its record.
    pub async fn go(
        self,
        db: &PgPool,
        options: &Options,
        progress: impl FnMut(&str),
    ) -> Result<Result<Counts, String>, String> {
        let Started { plan, run } = self;
        let mut counts = Counts {
            would_fetch: options.dry_run.then(Vec::new),
            ..Counts::default()
        };
        let mut walked = walk(db, plan, options, run.as_ref(), &mut counts, progress).await;
        if walked.is_ok() && counts.only_errors() {
            walked = Err("every page failed".to_string());
        }
        if let Some(run) = run {
            // Why a run failed is kept with what else went wrong
            counts.errors.extend(walked.clone().err());
            run.finish(db, &counts, walked.is_err())
                .await
                .map_err(|_| "could not record the run")?;
        }
        Ok(walked.map(|()| counts))
    }
}

/// Starts a crawl. Nothing starts when a path is none of the site's. All but
/// a dry run is recorded, as started by `by`, or by skali itself when there
/// is none.
pub async fn start(
    db: &PgPool,
    by: Option<UserId>,
    options: &Options,
) -> Result<Started, NotStarted> {
    let lock = match options.dry_run {
        true => None,
        false => Some(lock(db).await?),
    };
    let plan = plan(db, options).await.map_err(NotStarted::Refused)?;
    let run = match lock {
        Some(lock) => Some(run::record(db, lock, by).await.map_err(|_| unrecorded())?),
        None => None,
    };
    Ok(Started { plan, run })
}

/// Starts the crawl skali itself makes, of the whole site as `options` say.
/// None starts, and none is recorded, when a run would do nothing.
pub async fn start_scheduled(
    db: &PgPool,
    options: &Options,
) -> Result<Option<Started>, NotStarted> {
    // Held while looking, so that no crawl changes the library meanwhile
    let lock = lock(db).await?;
    let mut plan = plan(db, options).await.map_err(NotStarted::Refused)?;
    let robots = match fetch::client(&plan.source.user_agent) {
        Ok(client) => robots_of(&client, &plan.start, &plan.source).await,
        Err(error) => Err(error),
    };
    if let Ok(robots) = &robots {
        // When that cannot be told, the run is what finds out why
        if let Ok(true) = nothing_to_do(db, &plan.source, robots, options).await {
            lock.release().await.map_err(|_| {
                NotStarted::Refused("could not give up the lock of the crawl".to_string())
            })?;
            return Ok(None);
        }
    }
    // The run goes by the rules that were just looked at
    plan.robots = Some(robots);
    let run = run::record(db, lock, None)
        .await
        .map_err(|_| unrecorded())?;
    Ok(Some(Started {
        plan,
        run: Some(run),
    }))
}

fn unrecorded() -> NotStarted {
    NotStarted::Refused("could not record the run".to_string())
}

async fn lock(db: &PgPool) -> Result<run::Lock, NotStarted> {
    run::lock(db).await.map_err(|not| match not {
        run::NotStarted::AlreadyRunning => NotStarted::AlreadyRunning,
        run::NotStarted::Database => unrecorded(),
    })
}

/// The pages the library may no longer hold.
fn left_out(known: &BTreeMap<String, Known>, source: &Source, robots: &Robots) -> Vec<String> {
    known
        .keys()
        .filter(|path| !robots.allows(path) || due::excluded(path, source))
        .cloned()
        .collect()
}

/// Where a crawl of the whole site sets out from.
fn set_out(queue: &mut Queue, known: &BTreeMap<String, Known>) {
    queue.add("/".to_string());
    known
        .iter()
        .filter(|(_, page)| !page.gone)
        .for_each(|(path, _)| queue.add(path.clone()));
}

/// Adds what a page that is not fetched led to last time, which may still be
/// to fetch.
fn follow(queue: &mut Queue, page: &Known) {
    page.links
        .iter()
        .chain(&page.redirect_to)
        .for_each(|path| queue.add(path.clone()));
}

/// Whether a crawl of the whole site would neither remove nor fetch a page.
async fn nothing_to_do(
    db: &PgPool,
    source: &Source,
    robots: &Robots,
    options: &Options,
) -> Result<bool, sqlx::Error> {
    let known = store::known(db).await?;
    if !left_out(&known, source, robots).is_empty() {
        return Ok(false);
    }
    let now = Utc::now();
    let mut queue = Queue::default();
    set_out(&mut queue, &known);
    while let Some(path) = queue.paths.pop_front() {
        let Ok(section) = wanted(&path, source, robots) else {
            continue;
        };
        let before = known.get(&path);
        if fetches(source, section, before, options, now) {
            return Ok(false);
        }
        if let Some(page) = before {
            follow(&mut queue, page);
        }
    }
    Ok(true)
}

/// Fetches pages one at a time with the source's pause before each, and
/// tells `progress` how each one went. A whole crawl starts at `/` and every
/// page the library knows, follows the links it finds and fetches the pages
/// that are due. Nothing is fetched when robots.txt cannot be read.
pub async fn crawl(
    db: &PgPool,
    by: Option<UserId>,
    options: &Options,
    progress: impl FnMut(&str),
) -> Result<Counts, String> {
    let started = start(db, by, options).await.map_err(NotStarted::said)?;
    started.go(db, options, progress).await?
}

async fn walk(
    db: &PgPool,
    plan: Plan,
    options: &Options,
    run: Option<&run::Going>,
    counts: &mut Counts,
    mut progress: impl FnMut(&str),
) -> Result<(), String> {
    let Plan {
        source,
        start,
        mut queue,
        robots,
    } = plan;
    let named = !options.pages.is_empty();
    let mut known = store::known(db)
        .await
        .map_err(|_| "could not read the library")?;
    let now = Utc::now();
    let client = fetch::client(&source.user_agent)?;
    let robots = match robots {
        Some(robots) => robots?,
        // Not even robots.txt is fetched
        None if options.dry_run => robots::parse(""),
        None => robots_of(&client, &start, &source).await?,
    };
    let removals = match options.dry_run {
        true => Vec::new(),
        false => left_out(&known, &source, &robots),
    };
    for path in removals {
        store::remove(db, &path)
            .await
            .map_err(|_| format!("could not remove {path}"))?;
        counts.removed += u32::from(known.remove(&path).is_some_and(|page| page.held));
    }
    if !named {
        set_out(&mut queue, &known);
    }
    // Where each page that a link was found to is fetched, and where the
    // others are: where the start page is
    let mut found_at: HashMap<String, Url> = HashMap::new();
    let mut home = home_of(&known, &source).unwrap_or_else(|| start.clone());
    let mut told = 0;
    let mut asked_for = 0;
    let max = options.max.unwrap_or(source.max_pages);
    while let Some(path) = queue.paths.pop_front() {
        let mut tell = |left: usize, went: &str| {
            told += 1;
            progress(&format!("[{told}/{}] {path}: {went}", told + left));
        };
        let section = match wanted(&path, &source, &robots) {
            Ok(section) => section,
            Err(why) => {
                // Of a whole site only what is fetched is worth telling
                if named {
                    tell(queue.paths.len(), why);
                }
                continue;
            }
        };
        let before = known.get(&path);
        let fetch_now = fetches(&source, section, before, options, now);
        if fetch_now && asked_for == max {
            counts.limit_reached = true;
            break;
        }
        asked_for += u32::from(fetch_now);
        let planned = counts.would_fetch.as_mut().filter(|_| fetch_now);
        if let Some(planned) = planned {
            planned.push(Planned {
                section: section.name.clone(),
                path: path.clone(),
            });
        }
        if !fetch_now || options.dry_run {
            if let Some(page) = before.filter(|_| !named) {
                follow(&mut queue, page);
            }
            continue;
        }
        // The start page is always asked for at the start address
        let at = match path.as_str() {
            "/" => &start,
            _ => found_at.get(&path).unwrap_or(&home),
        };
        let url = at
            .join(&path)
            .map_err(|_| format!("{path} is no address"))?;
        // Readable while the run goes on, and kept if it is cut off
        if let Some(run) = run {
            let to_fetch = queue.paths.iter().filter(|path| {
                wanted(path, &source, &robots)
                    .is_ok_and(|section| fetches(&source, section, known.get(*path), options, now))
            });
            let progress = run::Progress {
                fetched: i64::from(asked_for - 1),
                queue_left: to_fetch.count() as i64,
                current_page: Some(path.clone()),
            };
            run.save(db, counts, &progress)
                .await
                .map_err(|_| "could not record the run")?;
        }
        let answer = match ask(&client, &url, &path, &source).await {
            Ok(answer) => answer,
            Err(error) => {
                counts.errors.push(format!("{path}: {error}"));
                tell(queue.paths.len(), &error);
                continue;
            }
        };
        let held = before.is_some_and(|page| page.held);
        let (html, url) = match answer {
            Reply::Page { html, url } => (html, url),
            Reply::Gone => {
                store::away(db, &path, url.as_str(), Away::Gone, now)
                    .await
                    .map_err(|_| format!("could not remove {path}"))?;
                counts.removed += u32::from(held);
                tell(queue.paths.len(), "gone");
                continue;
            }
            // Stops before any other page is asked for, and nothing is noted:
            // what the library holds stays, and the start page is still due
            Reply::Moved(_, Some(away)) if path == "/" => return Err(leads_away(&away)),
            Reply::Moved(moved, _) => {
                let target = moved.as_ref().map(|(path, _)| path.as_str());
                store::away(db, &path, url.as_str(), Away::Moved(target), now)
                    .await
                    .map_err(|_| format!("could not remember where {path} moved"))?;
                counts.removed += u32::from(held);
                let went = match target {
                    Some(target) => format!("moved to {target}"),
                    None => "moved to a page that is not crawled".to_string(),
                };
                if let Some((target, address)) = moved {
                    if path == "/" {
                        home = address.clone();
                    }
                    found_at.insert(target.clone(), address);
                    queue.add_next(target);
                }
                tell(queue.paths.len(), &went);
                continue;
            }
        };
        if path == "/" {
            home = url.clone();
        }
        // Each once, in the order of the page
        let mut linked = HashSet::new();
        let links: Vec<String> = extract::links(&html)
            .iter()
            .filter_map(|href| links::normalise(href, &url, &source))
            .filter(|path| linked.insert(path.clone()))
            .collect();
        if !named {
            for found in &links {
                found_at.entry(found.clone()).or_insert_with(|| url.clone());
                queue.add(found.clone());
            }
        }
        let extracted = extract::extract(&html, &url, &source);
        let page = Page {
            path: &path,
            url: url.as_str(),
            title: &extracted.title,
            markdown: &extracted.markdown,
            section: &section.name,
            links: &links,
            fetched: now,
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
    Ok(())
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
                all: false,
                max: None,
                section: None,
                dry_run: false,
            };
            crawl(app.db(), None, &options, |line| told.push(line.to_string()))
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
