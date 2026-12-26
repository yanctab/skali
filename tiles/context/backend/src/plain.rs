//! A chunk's Markdown as a person reads it. Pure.

use std::borrow::Cow;

use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};

/// The words of `markdown` without its marks. The numbers of a numbered list
/// stay, and so does what only looks like Markdown, such as `snake_case`.
pub fn text(markdown: &str) -> String {
    let mut text = String::new();
    // The number of the next item of each list that is open, if numbered
    let mut lists: Vec<Option<u64>> = Vec::new();
    for event in Parser::new_ext(&headed(markdown), Options::ENABLE_TABLES) {
        match event {
            // These can begin and end within a word
            Event::Start(Tag::Emphasis | Tag::Strong | Tag::Link { .. })
            | Event::End(TagEnd::Emphasis | TagEnd::Strong | TagEnd::Link) => {}
            Event::Start(Tag::List(first)) => {
                lists.push(first);
                text.push(' ');
            }
            Event::End(TagEnd::List(_)) => {
                lists.pop();
                text.push(' ');
            }
            Event::Start(Tag::Item) => {
                text.push(' ');
                if let Some(Some(number)) = lists.last_mut() {
                    text.push_str(&format!("{number}. "));
                    *number += 1;
                }
            }
            Event::Text(words)
            | Event::Code(words)
            | Event::Html(words)
            | Event::InlineHtml(words) => text.push_str(&words),
            _ => text.push(' '),
        }
    }
    text
}

/// A long table is split between chunks, and the later ones have no header
/// row, without which the rows are not read as a table. Their first row is
/// made one.
fn headed(markdown: &str) -> Cow<'_, str> {
    let mut lines = markdown.lines();
    let first = lines.next().unwrap_or_default();
    let second = lines.next().unwrap_or_default();
    if !first.starts_with("| ") || !first.ends_with(" |") || second.starts_with("| ---") {
        return Cow::Borrowed(markdown);
    }
    if second.starts_with("|---") {
        return Cow::Borrowed(markdown);
    }
    let cells = first.replace("\\|", "").matches('|').count() - 1;
    let (row, rest) = markdown.split_at(first.len());
    Cow::Owned(format!("{row}\n|{}{rest}", " --- |".repeat(cells.max(1))))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(markdown: &str) -> String {
        text(markdown)
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    }

    #[test]
    fn the_marks_of_markdown_are_left_out() {
        assert_eq!(
            words(
                "# Practice\n\nOn **Tuesdays at _17:30_**, see [the `hall`](https://club.example/a).\
                 \n\n- Shoes\n  - Indoor\n\n2. Pay\n3. Play\n\n![The pitch](a.png)"
            ),
            "Practice On Tuesdays at 17:30, see the hall. Shoes Indoor 2. Pay 3. Play The pitch"
        );
    }

    #[test]
    fn what_only_looks_like_markdown_is_kept() {
        let written =
            "snake_case_name, 2 * 3 = 6, team # 4, a [draft] and <b>as written</b> | here";
        assert_eq!(words(written), written);
    }

    #[test]
    fn rows_of_a_table_that_was_split_from_its_header_lose_their_marks() {
        assert_eq!(
            words("| Youth | 900 |\n| Senior | A \\| B |"),
            "Youth 900 Senior A | B"
        );
    }
}
