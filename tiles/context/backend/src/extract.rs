//! From a page's HTML to the Markdown the library holds. Pure.

use scraper::node::Node;
use scraper::{ElementRef, Html, Selector};
use url::Url;

use crate::source::Source;

/// What a page says.
#[derive(Debug)]
pub struct Extracted {
    /// The page's heading: its `pageTitle` element, else the first `h1` of the
    /// content element, else its `<title>`. Of the start page it is the site's
    /// name.
    pub title: String,
    /// The text of the content element. Headings are one level down, so that
    /// `#` is free for the title.
    pub markdown: String,
}

/// Elements whose text is not the page's.
const SKIPPED: &[&str] = &[
    "script", "style", "noscript", "form", "button", "select", "nav", "header", "footer", "dialog",
];

/// The roles of elements that are no part of the page's text.
const SKIPPED_ROLES: &[&str] = &["navigation", "dialog"];

/// The elements that may hold the page's heading although their text is left
/// out: a `header`, or the one `form` around a whole page.
const AROUND_A_HEADING: &[&str] = &["header", "form"];

/// What the ids and classes of Svenskalag's menu and login containers start
/// or end with, such as `siteMenu` or `loginModal`.
const CONTAINERS: &[&str] = &["menu", "login", "modal"];

/// The classes of what Svenskalag puts around a page's text: the banner with
/// the club's and team's name, the share box and list of other news of an
/// article, and the footer. They are not the source's to set, so they also
/// hold for a source saved before them. A list of news that is most of the
/// page's text is read all the same, see [`main_list`].
const CHROME: &[&str] = &[
    "header-desktop",
    "infobox-share",
    NEWS_LIST,
    "footer-footer",
];

/// The class of Svenskalag's lists of news.
const NEWS_LIST: &str = "list-group-news";

/// Elements that start and end a line.
const BLOCKS: &[&str] = &[
    "address",
    "article",
    "aside",
    "blockquote",
    "br",
    "caption",
    "dd",
    "div",
    "dl",
    "dt",
    "figcaption",
    "figure",
    "hr",
    "main",
    "ol",
    "p",
    "pre",
    "section",
    "table",
    "tbody",
    "tfoot",
    "thead",
    "ul",
];

/// The page at `base`. Its content element is the first of the source's ids
/// that it has, else its `<main>`, else its `<body>`.
pub fn extract(html: &str, base: &Url, source: &Source) -> Extracted {
    let page = Html::parse_document(html);
    let with_id = Selector::parse("[id]").expect("a selector");
    let listed = source.content_ids.iter().find_map(|id| {
        page.select(&with_id)
            .find(|element| element.attr("id") == Some(id.as_str()))
    });
    // A listed element is read from inside, so what is around it does not
    // matter; `main` and `body` may hold the form around the whole page
    let fallback = listed.is_none();
    let content = listed
        .or_else(|| first(&page, "main"))
        .or_else(|| first(&page, "body"))
        // A frameset has no body
        .unwrap_or_else(|| page.root_element());
    let wrapper = fallback.then(|| wrapping_form(content)).flatten();
    let element_title =
        || first(&page, "title").map(|title| one_line(&title.text().collect::<String>()));
    // The start page has no heading of its own: the first it has is a news
    // item's
    let site = (base.path() == "/")
        .then(|| site_name(&page).or_else(element_title))
        .flatten();
    let title = site
        .or_else(|| heading(&page, content, wrapper, source))
        .or_else(element_title)
        .unwrap_or_default();
    let mut read: Vec<ElementRef> = wrapper.into_iter().collect();
    read.extend(main_list(content, &read));
    // Without links the lines are the same ones as plain text
    let lines = |base: Option<&Url>| {
        let mut writer = Writer::new(base);
        writer.read = read.clone();
        writer.children(content);
        writer.finish()
    };
    Extracted {
        title,
        markdown: joined(kept(lines(Some(base)), &lines(None), source)),
    }
}

/// The form that holds most of the text of `content`, as the one ASP.NET puts
/// around a whole page does: it is read like any other element.
fn wrapping_form(content: ElementRef) -> Option<ElementRef> {
    let length = |element: ElementRef| -> usize {
        element
            .descendants()
            .filter(|node| {
                let parent = node.parent().and_then(ElementRef::wrap);
                !parent.is_some_and(|parent| matches!(parent.value().name(), "script" | "style"))
            })
            .filter_map(|node| node.value().as_text())
            .map(|text| text.chars().filter(|c| !c.is_whitespace()).count())
            .sum()
    };
    let forms = Selector::parse("form").expect("a selector");
    let whole = length(content);
    content
        .select(&forms)
        .find(|form| 2 * length(*form) > whole)
}

/// The page's `og:site_name`, if it has one.
fn site_name(page: &Html) -> Option<String> {
    let meta = first(page, r#"meta[property="og:site_name"]"#)?;
    let name = one_line(meta.attr("content")?);
    (!name.is_empty()).then_some(name)
}

/// The list of news that holds most of the text of `content`, as that of a page
/// of news does: the one beside an article is a small part of it. Only the
/// text the page would give counts, not that of menus and the like.
fn main_list<'a>(content: ElementRef<'a>, read: &[ElementRef<'a>]) -> Option<ElementRef<'a>> {
    let length = |element: ElementRef<'a>, list: ElementRef<'a>| -> usize {
        let mut writer = Writer::new(None);
        writer.read = read.to_vec();
        writer.read.push(list);
        writer.children(element);
        let lines = writer.finish();
        lines
            .iter()
            .flat_map(|line| line.chars())
            .filter(|c| !c.is_whitespace())
            .count()
    };
    let lists = Selector::parse(&format!(".{NEWS_LIST}")).expect("a selector");
    content
        .select(&lists)
        .find(|list| 2 * length(*list, *list) > length(content, *list))
}

/// The text of the page's `pageTitle` element, else of the first `h1` in its
/// content element; of neither one that is in a part left out.
fn heading(
    page: &Html,
    content: ElementRef,
    wrapper: Option<ElementRef>,
    source: &Source,
) -> Option<String> {
    let text = |element: ElementRef| {
        let mut writer = Writer::new(None);
        writer.children(element);
        let lines = writer.finish();
        let lines = kept(lines.clone(), &lines, source);
        let line = lines.first()?.trim_start_matches(['#', '-', ' ']);
        Some(line.to_string())
    };
    // Whether the element, and all around it up to the content element or the
    // body, is part of the page
    let shown = |element: ElementRef, around: &[&str]| {
        std::iter::once(element)
            .chain(element.ancestors().filter_map(ElementRef::wrap))
            .take_while(|element| element.value().name() != "body" && *element != content)
            .all(|element| {
                Some(element) == wrapper
                    || around.contains(&element.value().name())
                    || !skipped(element)
            })
    };
    let titled = Selector::parse("#pageTitle, .pageTitle").expect("a selector");
    let headings = Selector::parse("h1").expect("a selector");
    page.select(&titled)
        .filter(|element| shown(*element, AROUND_A_HEADING))
        .find_map(text)
        .or_else(|| {
            content
                .select(&headings)
                .filter(|element| shown(*element, &[]))
                .find_map(text)
        })
}

fn first<'a>(page: &'a Html, selector: &str) -> Option<ElementRef<'a>> {
    let selector = Selector::parse(selector).expect("a selector");
    page.select(&selector).next()
}

/// Where the page's links lead, the menus' too: they are how pages are found.
pub fn links(html: &str) -> Vec<String> {
    let linked = Selector::parse("a[href]").expect("a selector");
    Html::parse_document(html)
        .select(&linked)
        .filter_map(|link| link.attr("href").map(str::to_string))
        .collect()
}

/// The lines before the first "cut at" line, without the "remove" lines.
/// `text` has each line without links, and that is what is compared; a
/// heading's or a list item's mark does not count.
fn kept(lines: Vec<String>, text: &[String], source: &Source) -> Vec<String> {
    let among = |listed: &[String], line: &str| {
        let text = line.trim_start_matches(['#', '-', ' ']);
        listed.iter().any(|listed| listed == text)
    };
    lines
        .into_iter()
        .zip(text)
        .take_while(|(_, text)| !among(&source.cut_at, text))
        .filter(|(_, text)| !among(&source.remove, text))
        .map(|(line, _)| line)
        .collect()
}

/// Runs of white space, the non-breaking too, as one space.
fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A list's items and a table's rows stay together; other lines are
/// paragraphs.
fn joined(lines: Vec<String>) -> String {
    let mut text = String::new();
    let mut last = "";
    for line in &lines {
        if !text.is_empty() {
            let together = ["- ", "| "]
                .iter()
                .any(|start| last.starts_with(start) && line.starts_with(start));
            text.push_str(if together { "\n" } else { "\n\n" });
        }
        text.push_str(line);
        last = line;
    }
    text
}

/// Whether the element and all in it are left out.
fn skipped(element: ElementRef) -> bool {
    let value = element.value();
    SKIPPED.contains(&value.name())
        || value
            .attr("role")
            .is_some_and(|role| SKIPPED_ROLES.contains(&role))
        || value.classes().any(|class| CHROME.contains(&class))
        || value.id().into_iter().chain(value.classes()).any(|name| {
            let name = name.to_ascii_lowercase();
            CONTAINERS
                .iter()
                .any(|word| name.starts_with(word) || name.ends_with(word))
        })
}

struct Writer<'a> {
    /// What the page's links are relative to; without it they are plain text.
    base: Option<&'a Url>,
    lines: Vec<String>,
    line: String,
    /// What the next line starts with: a heading's or a list item's mark.
    mark: String,
    /// The table has no row yet, so the next one is its header.
    first_row: bool,
    /// Elements that are read although their like are left out: the form
    /// around the page and the list of news that is the page.
    read: Vec<ElementRef<'a>>,
}

impl<'a> Writer<'a> {
    fn new(base: Option<&'a Url>) -> Self {
        Writer {
            base,
            lines: Vec::new(),
            line: String::new(),
            mark: String::new(),
            first_row: true,
            read: Vec::new(),
        }
    }

    fn end_line(&mut self) {
        let line = one_line(&self.line);
        self.line.clear();
        if !line.is_empty() {
            self.lines
                .push(format!("{}{line}", std::mem::take(&mut self.mark)));
        }
    }

    fn finish(mut self) -> Vec<String> {
        self.end_line();
        self.lines
    }

    fn children(&mut self, element: ElementRef) {
        for child in element.children() {
            match child.value() {
                Node::Text(text) => self.line.push_str(text),
                Node::Element(_) => {
                    if let Some(child) = ElementRef::wrap(child) {
                        self.element(child);
                    }
                }
                _ => {}
            }
        }
    }

    fn element(&mut self, element: ElementRef) {
        match element.value().name() {
            _ if !self.read.contains(&element) && skipped(element) => {}
            "a" => self.link(element),
            name @ ("h1" | "h2" | "h3" | "h4" | "h5" | "h6") => {
                let level = match name {
                    "h1" => "## ",
                    "h2" => "### ",
                    _ => "#### ",
                };
                self.marked(element, level);
            }
            "li" => self.marked(element, "- "),
            "table" => {
                self.end_line();
                let outer = std::mem::replace(&mut self.first_row, true);
                self.children(element);
                self.end_line();
                self.first_row = outer;
            }
            "tr" => self.row(element),
            name if BLOCKS.contains(&name) => {
                self.end_line();
                self.children(element);
                self.end_line();
            }
            _ => self.children(element),
        }
    }

    fn marked(&mut self, element: ElementRef, mark: &str) {
        self.end_line();
        self.mark = mark.to_string();
        self.children(element);
        self.end_line();
        self.mark.clear();
    }

    fn row(&mut self, row: ElementRef) {
        self.end_line();
        let cells: Vec<String> = row
            .children()
            .filter_map(ElementRef::wrap)
            .filter(|cell| matches!(cell.value().name(), "td" | "th"))
            .map(|cell| {
                let mut writer = Writer::new(self.base);
                writer.read = self.read.clone();
                writer.children(cell);
                writer.finish().join(" ").replace('|', "\\|")
            })
            .collect();
        if cells.iter().all(String::is_empty) {
            return;
        }
        self.lines.push(format!("| {} |", cells.join(" | ")));
        if std::mem::take(&mut self.first_row) {
            self.lines
                .push(format!("|{}", " --- |".repeat(cells.len())));
        }
    }

    /// A link to a page stays one; of any other only the text is kept.
    fn link(&mut self, link: ElementRef) {
        let mut inner = Writer::new(self.base);
        inner.read = self.read.clone();
        inner.children(link);
        let text = inner.finish().join(" ");
        let address = link.attr("href").and_then(|href| self.address(href));
        let written = link.text().collect::<String>();
        if written.starts_with(char::is_whitespace) {
            self.line.push(' ');
        }
        match address {
            Some(address) if !text.is_empty() => {
                self.line.push_str(&format!("[{text}]({address})"));
            }
            _ => self.line.push_str(&text),
        }
        if written.ends_with(char::is_whitespace) {
            self.line.push(' ');
        }
    }

    /// The absolute address a link may keep: of a web page, and not an
    /// e-mail address, which Svenskalag writes in ROT13 (`znvy` is `mail`).
    fn address(&self, href: &str) -> Option<String> {
        let href = href.trim();
        if href.starts_with('#') || href.contains("znvy") {
            return None;
        }
        let url = self.base?.join(href).ok()?;
        matches!(url.scheme(), "http" | "https")
            .then(|| url.as_str().replace('(', "%28").replace(')', "%29"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::source;
    use url::Url;

    const FEES: &str = include_str!("../tests/fixtures/example-club-fees.html");

    fn extracted(html: &str) -> Extracted {
        let base = Url::parse("https://club.example/sida/1/avgifter").unwrap();
        extract(html, &base, &source::defaults())
    }

    const NEWS: &str = include_str!("../tests/fixtures/example-club-news.html");

    #[test]
    fn remove_lines_are_dropped_and_the_text_ends_before_a_cut_line() {
        assert_eq!(
            extracted(NEWS).markdown,
            "### Höststart\n\nTräningen börjar i augusti.\n\nSpara datumet i kalendern."
        );
    }

    #[test]
    fn headings_lists_tables_and_links_are_kept_and_contact_links_dropped() {
        let page = extracted(FEES);
        assert_eq!(
            (page.title.as_str(), page.markdown.as_str()),
            (
                "Avgifter",
                "## Avgifter\n\
                 \n\
                 Alla medlemmar betalar en [medlemsavgift](https://club.example/sida/2/medlemskap) \
                 och en [träningsavgift](https://club.example/sida/1/traningsavgift).\n\
                 \n\
                 ### Så betalar du\n\
                 \n\
                 - Via [betaltjänsten](https://pay.example/club?ref=1)\n\
                 - På kansliet\n\
                 \n\
                 #### Avgifter per år\n\
                 \n\
                 | Grupp | Avgift |\n\
                 | --- | --- |\n\
                 | Ungdom | 900 kr |\n\
                 | [Senior](https://club.example/sida/3/senior) | 1 400 kr |\n\
                 \n\
                 Frågor? Mejla kansliet, ring oss eller skriv till kassören.\n\
                 \n\
                 Visa mer Till toppen"
            )
        );
    }

    #[test]
    fn the_first_listed_id_that_the_page_has_is_the_content_element() {
        let columns = |ids: &str| extracted(ids).markdown;
        assert_eq!(
            [
                columns(
                    r#"<div id="siteCol">Column</div><div id="contentContainer">Container</div>"#
                ),
                columns(r#"<div id="other">Other</div><div id="siteCol">Column</div>"#),
            ],
            ["Container", "Column"]
        );
    }

    #[test]
    fn a_page_without_a_listed_id_gives_its_main_element_else_its_body() {
        assert_eq!(
            [
                extracted("<body><div>Around</div><main>Main text</main></body>").markdown,
                extracted("<title>Club</title><body><div>Body text</div></body>").markdown,
            ],
            ["Main text", "Body text"]
        );
    }

    const SITE_COL: &str = include_str!("../tests/fixtures/example-club-sitecol-fees.html");

    #[test]
    fn menus_dialogs_and_login_markup_are_left_out() {
        assert_eq!(
            extracted(SITE_COL).markdown,
            "## Medlemsavgifter\n\nAvgiften betalas senast i mars."
        );
    }

    #[test]
    fn a_pages_title_is_its_heading_and_only_then_the_title_element() {
        let title = |body: &str| extracted(&format!("<title>Example Club</title>{body}")).title;
        assert_eq!(
            [
                title(
                    r#"<header><div class="pageTitle">Fees <span><button>Edit</button></span>
                    <div>Spara</div></div></header><h1>Juniors</h1>"#
                ),
                title(
                    r#"<div class="modal"><h1>Log in</h1></div><h1>Junior <a href="/a">rules</a></h1>"#
                ),
                title("<p>No heading</p>"),
            ],
            ["Fees", "Junior rules", "Example Club"]
        );
    }

    /// Svenskalag's pages are ASP.NET's: all of one is in one form.
    #[test]
    fn a_form_around_the_whole_page_leaves_its_text_and_title() {
        let base = Url::parse("https://club.example/sida/1").unwrap();
        // With the listed ids, and with none of them
        let mut unlisted = source::defaults();
        unlisted.content_ids.clear();
        for html in [
            include_str!("../tests/fixtures/example-club-aspnet-container.html"),
            include_str!("../tests/fixtures/example-club-aspnet-sitecol.html"),
        ] {
            for source in [&source::defaults(), &unlisted] {
                let page = extract(html, &base, source);
                assert_eq!(
                    (page.title.as_str(), page.markdown.as_str()),
                    (
                        "Lånekläder",
                        "## Lånekläder\n\nMatchtröjor lånas ut av materialaren inför varje \
                         säsong och lämnas tillbaka tvättade när säsongen är slut."
                    )
                );
            }
        }
    }

    #[test]
    fn without_a_content_element_a_form_that_holds_little_of_the_page_is_left_out() {
        let page = extracted(
            "<body><p>The club lends shirts to every player.</p><form><label>Email</label></form></body>",
        );
        assert_eq!(page.markdown, "The club lends shirts to every player.");
    }

    #[test]
    fn a_cut_or_remove_line_that_is_a_link_still_matches() {
        assert_eq!(
            extracted(
                r##"<p>Text.</p><h4><a href="/a">Spara</a></h4><ul><li><a href="/b">Redigera</a>
                <b>sidrubrik</b></li></ul><p>More.</p>
                <div><a href="https://pay.example/"><img src="a.png"> Levererat av</a></div>
                <p>Below.</p>"##
            )
            .markdown,
            "Text.\n\nMore."
        );
    }

    #[test]
    fn the_banner_with_the_clubs_and_teams_name_is_left_out() {
        assert_eq!(
            extracted(
                r#"<div id="siteCol"><div class="header header-desktop"><div class="header-text">
                <h4>Example Club</h4><h5>Juniors</h5></div></div><p>Text.</p></div>"#
            )
            .markdown,
            "Text."
        );
    }

    #[test]
    fn the_sites_footer_is_left_out_whatever_the_cut_lines_are() {
        let base = Url::parse("https://club.example/sida/1").unwrap();
        let mut source = source::defaults();
        source.cut_at.clear();
        let page = extract(
            r#"<div id="siteCol"><p>Text.</p><div class="footer"><div class="footer-footer">
            <a href="https://money.example/">Tjäna pengar till föreningen</a>
            <a href="https://vendor.example/">Levererat av</a></div></div></div>"#,
            &base,
            &source,
        );
        assert_eq!(page.markdown, "Text.");
    }

    #[test]
    fn the_share_box_of_a_news_article_is_left_out() {
        assert_eq!(
            extracted(
                r#"<div id="siteCol"><div class="infobox-holder infobox-share">Dela nyhet
                <a href="https://share.example/a">Facebook</a> <a href="/rss">Nyheter via RSS</a>
                </div><p>Text.</p></div>"#
            )
            .markdown,
            "Text."
        );
    }

    /// A parser drops a form inside the form around the page, so the list is
    /// not left out with it.
    #[test]
    fn the_list_of_other_news_is_left_out_also_when_its_form_is_in_another() {
        let base = Url::parse("https://club.example/lag/nyheter/3").unwrap();
        let mut unlisted = source::defaults();
        unlisted.content_ids.clear();
        let html = include_str!("../tests/fixtures/example-club-chrome-news.html");
        for source in [&source::defaults(), &unlisted] {
            assert_eq!(
                extract(html, &base, source).markdown,
                "### Cupen är spelad\n\nLaget spelade fyra matcher under helgen och tackar alla \
                 föräldrar som körde.\n\n\
                 Nästa cup går i maj. Anmäl er till lagledaren senast den sista mars, så att vi \
                 hinner boka boende och buss."
            );
        }
    }

    #[test]
    fn the_start_pages_title_is_the_sites_name_not_a_news_items_heading() {
        let title = |head: &str| {
            let base = Url::parse("https://club.example/").unwrap();
            let html = format!(
                "<head>{head}</head><body><div id=\"siteCol\"><h1>Cup won</h1></div></body>"
            );
            extract(&html, &base, &source::defaults()).title
        };
        assert_eq!(
            [
                title(
                    r#"<meta property="og:site_name" content="Example Club"><title>Start</title>"#
                ),
                title("<title>Example Club</title>"),
            ],
            ["Example Club", "Example Club"]
        );
    }

    #[test]
    fn a_news_list_that_holds_most_of_the_pages_text_is_kept() {
        assert_eq!(
            extracted(include_str!(
                "../tests/fixtures/example-club-news-list.html"
            ))
            .markdown,
            "## Nyheter\n\n[Träningen flyttas till måndagar](https://club.example/lag/nyheter/1) \
             [Kallelse till årsmötet](https://club.example/lag/nyheter/2)"
        );
    }
}
