//! Reading the page that lists the club's teams. Pure.

use std::collections::HashSet;

use scraper::{ElementRef, Html, Selector};
use url::Url;

use crate::html::quietly;
use crate::website;

/// A team as the list has it.
#[derive(Debug, PartialEq, Eq)]
pub struct Listed {
    pub name: String,
    /// The heading it is listed under; empty when there is none.
    pub group: String,
    /// The path of the team's page.
    pub path: String,
}

/// The links to teams; the site's menu links to them without this markup.
const TEAM_LINK: &str = "div.panel.panel-default > div.panel-collapse > div.list-group \
                         > div.list-group-item > a.ListLinkGrey";

/// The teams on the list at `address`, in its order, each only once.
pub fn teams(html: &str, address: &Url) -> Vec<Listed> {
    quietly(|| listed(html, address))
}

fn listed(html: &str, address: &Url) -> Vec<Listed> {
    let page = Html::parse_document(html);
    let links = Selector::parse(TEAM_LINK).expect("a selector");
    let bold = Selector::parse("b").expect("a selector");
    let mut seen = HashSet::new();
    page.select(&links)
        .filter_map(|link| {
            let name = spaced(link.select(&bold).next()?.text());
            let path = team_path(link.attr("href")?, address)?;
            (!name.is_empty() && seen.insert(path.clone())).then(|| Listed {
                name,
                group: group_of(link),
                path,
            })
        })
        .collect()
}

/// The path of the page a link leads to, if that can be a team's page: one on
/// the same website, and no profile or form.
fn team_path(href: &str, address: &Url) -> Option<String> {
    let url = address.join(href.trim()).ok()?;
    let path = url.path();
    let no_team = ["/profil/", "/formular/"]
        .iter()
        .any(|part| path.contains(part));
    (website::same(&url, address) && !no_team).then(|| path.to_string())
}

/// The title of the link's panel, which may stand next to the number of teams.
/// Without one: the panel's text that is not in its list of teams.
fn group_of(link: ElementRef) -> String {
    let Some(panel) = link
        .ancestors()
        .filter_map(ElementRef::wrap)
        .find(|element| element.value().classes().any(|class| class == "panel"))
    else {
        return String::new();
    };
    let title = Selector::parse("h4.panel-title").expect("a selector");
    if let Some(title) = panel.select(&title).next() {
        return spaced(title.text());
    }
    let outside = panel
        .descendants()
        .filter(|node| {
            !node
                .ancestors()
                .filter_map(ElementRef::wrap)
                .any(|element| {
                    element
                        .value()
                        .classes()
                        .any(|class| class == "panel-collapse")
                })
        })
        .filter_map(|node| node.value().as_text().map(|text| &**text));
    spaced(outside)
}

/// The pieces of a text with one space between its words.
fn spaced<'a>(pieces: impl Iterator<Item = &'a str>) -> String {
    let text: String = pieces.collect();
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}
