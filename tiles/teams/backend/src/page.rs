//! Reading a team's page: the lines of its introduction. Pure.

use scraper::{ElementRef, Html, Node, Selector};

use crate::html::quietly;

/// The texts of the introduction, at the top of the main column.
const BLOCK: &str = "div.colMid div.section-content.published div.template-text";

/// The news, which names players: never read.
const NEWS: &str = "start-news";

/// The lines of the introduction, block by block. A blank line is empty.
pub fn introduction(html: &str) -> Vec<Vec<String>> {
    quietly(|| blocks(html))
}

fn blocks(html: &str) -> Vec<Vec<String>> {
    let page = Html::parse_document(html);
    let blocks = Selector::parse(BLOCK).expect("a selector");
    let paragraphs = Selector::parse("p").expect("a selector");
    page.select(&blocks)
        .filter(|block| !in_news(*block))
        .map(|block| block.select(&paragraphs).flat_map(lines).collect())
        .collect()
}

fn in_news(block: ElementRef) -> bool {
    let mut around = block.ancestors().filter_map(ElementRef::wrap);
    around.any(|element| element.value().classes().any(|class| class == NEWS))
}

/// A paragraph is a line, or several when it has line breaks.
fn lines(paragraph: ElementRef) -> Vec<String> {
    let mut lines = vec![String::new()];
    for node in paragraph.descendants() {
        match node.value() {
            Node::Text(text) => lines.last_mut().expect("a line").push_str(text),
            Node::Element(element) if element.name() == "br" => lines.push(String::new()),
            _ => {}
        }
    }
    let mut lines: Vec<String> = lines
        .iter()
        .map(|line| line.split_whitespace().collect::<Vec<_>>().join(" "))
        .collect();
    // A break at the end of a paragraph does not show
    while lines.len() > 1 && lines.last().is_some_and(String::is_empty) {
        lines.pop();
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_paragraph_of_a_block_is_a_line() {
        let html = "<div class=\"colMid\">\
             <div class=\"section-content published\"><div class=\"template template-type-1\">\
             <div class=\"template-text\"><p><strong>Coaches:</strong></p><p>Anna\n Example</p>\
             <p>&nbsp;</p><p>Bertil Example<br>070-000 00 00<br></p></div></div></div>\
             <div class=\"section-content published\"><div class=\"template template-type-10\">\
             <a class=\"btn\">Join</a></div></div>\
             <div class=\"section-content published\"><div class=\"template template-type-1\">\
             <div class=\"template-text\"><p>Welcome</p></div></div></div></div>";
        assert_eq!(
            introduction(html),
            [
                vec![
                    "Coaches:",
                    "Anna Example",
                    "",
                    "Bertil Example",
                    "070-000 00 00"
                ],
                vec!["Welcome"],
            ]
        );
    }

    #[test]
    fn a_page_without_an_introduction_has_no_lines() {
        let html = "<div class=\"colMid\"><h1>Youth Red</h1></div><p>Coaches</p>";
        assert!(introduction(html).is_empty());
    }

    #[test]
    fn nothing_in_the_news_is_read() {
        let news = "<div class=\"section-content published\">\
             <div class=\"template-text\"><p>Ledare: Bertil Example</p></div></div>";
        let html = format!(
            "<div class=\"colMid\"><div class=\"section-content published\">\
             <div class=\"template-text\"><p>Welcome</p></div></div>\
             <div class=\"start-news\"><a class=\"HeadLink\">Match</a>\
             <div class=\"template-text\"><p>Ledare: Anna Example</p></div>{news}</div></div>"
        );
        assert_eq!(introduction(&html), [vec!["Welcome"]]);
    }
}
