//! Fetching the team list and the teams' pages, as politely as the source says (ADR 0028 §4):
//! `robots.txt` first, the pause between requests, and only the redirects
//! that are followed here.

use std::time::Duration;

use skali_crawling::fetch::{self, Answer, Client};
use skali_crawling::robots::{self, Robots};
use url::Url;

use crate::source::Source;
use crate::website;

/// The most redirects that are followed.
const HOPS: usize = 5;

/// The one who asks: every request but the first waits the source's pause.
struct Asker {
    client: Client,
    pause: Duration,
    asked: bool,
}

impl Asker {
    async fn ask(&mut self, url: &Url) -> Result<Answer, String> {
        if std::mem::replace(&mut self.asked, true) {
            tokio::time::sleep(self.pause).await;
        }
        fetch::fetch(&self.client, url).await
    }

    /// The rules of the site of `url`, and the address they were found at;
    /// without them nothing is fetched. Only a redirect to the `robots.txt`
    /// of the same website is followed.
    async fn robots_of(&mut self, url: &Url) -> Result<(Robots, Url), String> {
        let unread = |why: &str| format!("could not read robots.txt, nothing is fetched: {why}");
        let mut at = url
            .join("/robots.txt")
            .map_err(|_| unread("the address is not valid"))?;
        for _ in 0..=HOPS {
            let location = match self.ask(&at).await.map_err(|why| unread(&why))? {
                Answer::Text(text) => return Ok((robots::parse(&text), at)),
                Answer::Gone => return Err(unread("the site has none there")),
                Answer::Moved(location) => location,
            };
            at = at
                .join(&location)
                .ok()
                .filter(|to| website::same(to, url) && to.path() == "/robots.txt")
                .ok_or_else(|| unread("it is redirected elsewhere"))?;
        }
        Err(unread("too many redirects"))
    }
}

/// The club's website, once its team list has been read: the pages of the
/// teams are asked for under the same rules.
pub struct Site {
    asker: Asker,
    /// The rules of the site of `found`.
    robots: Robots,
    /// Where the team list was found.
    pub found: Url,
}

impl Site {
    /// The page of a team, by its path. No redirect is followed.
    pub async fn team_page(&mut self, path: &str) -> Result<String, String> {
        // Set as a path, so that `//other.example` cannot name another website
        let mut url = self.found.clone();
        url.set_path(path);
        url.set_query(None);
        url.set_fragment(None);
        if !self.robots.allows(url.path()) {
            return Err("robots.txt does not allow the page".to_string());
        }
        match self.asker.ask(&url).await? {
            Answer::Text(html) => Ok(html),
            Answer::Gone => Err("the site has no page at the address".to_string()),
            Answer::Moved(_) => Err("the page is redirected".to_string()),
        }
    }
}

/// The team list at the source's `address`: its HTML, and the site it is on.
pub async fn list_page(source: &Source, address: &Url) -> Result<(String, Site), String> {
    let mut asker = Asker {
        client: fetch::client(&source.user_agent())?,
        pause: Duration::from_millis(source.pause_ms.into()),
        asked: false,
    };
    let (mut robots, found) = asker.robots_of(address).await?;
    // Where the rules in hand hold: a redirected `robots.txt` speaks for
    // both ends
    let mut ruled = [address.origin(), found.origin()];
    let mut url = address.clone();
    for _ in 0..=HOPS {
        if !ruled.contains(&url.origin()) {
            let (other, found) = asker.robots_of(&url).await?;
            robots = other;
            ruled = [url.origin(), found.origin()];
        }
        let path = match url.query() {
            Some(query) => format!("{}?{query}", url.path()),
            None => url.path().to_string(),
        };
        if !robots.allows(&path) {
            return Err("robots.txt does not allow the list".to_string());
        }
        let location = match asker.ask(&url).await? {
            Answer::Text(html) => {
                let site = Site {
                    asker,
                    robots,
                    found: url,
                };
                return Ok((html, site));
            }
            Answer::Gone => return Err("the site has no page at the address".to_string()),
            Answer::Moved(location) => location,
        };
        url = url
            .join(&location)
            .map_err(|_| "the redirect leads to no address")?;
        if !website::same(&url, address) {
            return Err("the list is redirected to another website".to_string());
        }
    }
    Err("too many redirects".to_string())
}
