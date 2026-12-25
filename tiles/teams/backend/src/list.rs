//! Reading the page that lists the club's teams. Pure.

use std::collections::HashSet;

use scraper::{ElementRef, Html, Selector};
use url::Url;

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
    let page = Html::parse_document(html);
    let links = Selector::parse(TEAM_LINK).expect("a selector");
    let bold = Selector::parse("b").expect("a selector");
    let mut seen = HashSet::new();
    page.select(&links)
        .filter_map(|link| {
            let name = spaced(link.select(&bold).next()?.text());
            let path = address.join(link.attr("href")?.trim()).ok()?.path().to_string();
            (!name.is_empty() && seen.insert(path.clone())).then(|| Listed {
                name,
                group: group_of(link),
                path,
            })
        })
        .collect()
}

/// The text of the link's panel that is not in its list of teams.
fn group_of(link: ElementRef) -> String {
    let Some(panel) = link
        .ancestors()
        .filter_map(ElementRef::wrap)
        .find(|element| element.value().classes().any(|class| class == "panel"))
    else {
        return String::new();
    };
    let outside = panel
        .descendants()
        .filter(|node| {
            !node
                .ancestors()
                .filter_map(ElementRef::wrap)
                .any(|element| element.value().classes().any(|class| class == "panel-collapse"))
        })
        .filter_map(|node| node.value().as_text().map(|text| &**text));
    spaced(outside)
}

/// The pieces of a text with one space between its words.
fn spaced<'a>(pieces: impl Iterator<Item = &'a str>) -> String {
    let text: String = pieces.collect();
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}
