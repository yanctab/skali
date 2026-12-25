//! The running headers and footers of a PDF: what repeats at the top and the
//! bottom of its pages. pdftotext writes them among the text, with a form
//! feed after each page.
//!
//! Losing text is worse than keeping a header, so a line is left out only if
//! it is the outermost one of the last page and of every other page, the first
//! apart, and there are three such pages at least. What it says is not lost:
//! see [`without_running_lines`].

/// How many lines a header or a footer may have.
const DEPTH: usize = 3;
/// On how many pages a line has to be to count as repeated.
const PAGES: usize = 3;

/// The text of the pages without their headers and footers. A line of them
/// that the rest of the text does not say is said once: of a header before
/// the text, of a footer after it. Page numbers are not said at all.
pub fn without_running_lines(text: &str) -> String {
    let mut pages: Vec<Page> = text
        .split('\u{c}')
        .enumerate()
        .map(|(number, text)| Page::new(number, text))
        .filter(|page| !page.lines.is_empty())
        .collect();
    let mut header = leave_out(&mut pages, Edge::Top);
    let mut footer = leave_out(&mut pages, Edge::Bottom);
    // Found from the outside in
    footer.reverse();
    let said = |line: &str| pages.iter().any(|page| page.lines.contains(&line));
    header.retain(|line| !said(line));
    footer.retain(|line| !said(line));
    let mut whole = header.join("\n");
    whole.push_str("\n\n");
    whole.push_str(&join(&pages));
    whole.push_str("\n\n");
    whole.push_str(&footer.join("\n"));
    whole
}

/// A page's lines, those without words left out at both ends.
struct Page<'a> {
    /// Which page of the file it is, from 0.
    number: usize,
    lines: Vec<&'a str>,
    cut_top: bool,
    cut_bottom: bool,
}

impl<'a> Page<'a> {
    fn new(number: usize, text: &'a str) -> Page<'a> {
        let mut page = Page {
            number,
            lines: text.lines().map(str::trim).collect(),
            cut_top: false,
            cut_bottom: false,
        };
        page.trim();
        page
    }

    fn trim(&mut self) {
        let words = |line: &&str| !line.is_empty();
        let end = self.lines.iter().rposition(words).map_or(0, |at| at + 1);
        self.lines.truncate(end);
        let start = self.lines.iter().position(words).unwrap_or(0);
        self.lines.drain(..start);
    }
}

#[derive(Clone, Copy)]
enum Edge {
    Top,
    Bottom,
}

/// Takes the repeated lines of one edge off the pages, and gives those that
/// are the same on every page, the outermost first.
fn leave_out<'a>(pages: &mut [Page<'a>], edge: Edge) -> Vec<&'a str> {
    let outermost = |page: &Page<'a>| match edge {
        Edge::Top => page.lines.first().copied(),
        Edge::Bottom => page.lines.last().copied(),
    };
    let mut same = Vec::new();
    for _ in 0..DEPTH {
        let Some(last) = pages.last() else { break };
        let Some(line) = outermost(last) else { break };
        let last = last.number;
        let repeats: Vec<bool> = pages
            .iter()
            .map(|page| {
                outermost(page).is_some_and(|other| repeats(other, page.number, line, last))
            })
            .collect();
        let found = repeats.iter().filter(|found| **found).count();
        let all_but_the_first = pages
            .iter()
            .zip(&repeats)
            .all(|(page, found)| *found || page.number == 0);
        if found < PAGES || !all_but_the_first {
            break;
        }
        let mut unchanged = true;
        for (page, _) in pages.iter_mut().zip(repeats).filter(|(_, found)| *found) {
            unchanged &= outermost(page) == Some(line);
            match edge {
                Edge::Top => {
                    page.lines.remove(0);
                    page.cut_top = true;
                }
                Edge::Bottom => {
                    page.lines.pop();
                    page.cut_bottom = true;
                }
            }
            page.trim();
        }
        if unchanged {
            same.push(line);
        }
    }
    same
}

/// Whether two lines of two pages are the same one: word for word, or but for
/// a number that counts the pages.
fn repeats(line: &str, page: usize, other: &str, other_page: usize) -> bool {
    let (words, numbers) = parts(line);
    let (other_words, other_numbers) = parts(other);
    words == other_words
        && numbers
            .iter()
            .zip(&other_numbers)
            .enumerate()
            .all(|(at, (number, other))| {
                number == other
                    || (counts_pages(&words, at)
                        && offset(number, page)
                            .zip(offset(other, other_page))
                            .is_some_and(|(one, two)| one == two))
            })
}

/// A line's text between its numbers, and the numbers.
fn parts(line: &str) -> (Vec<&str>, Vec<&str>) {
    let digit = |c: char| c.is_ascii_digit();
    let mut words = Vec::new();
    let mut numbers = Vec::new();
    let mut rest = line;
    while let Some(start) = rest.find(digit) {
        let (before, from) = rest.split_at(start);
        let end = from.find(|c| !digit(c)).unwrap_or(from.len());
        words.push(before);
        numbers.push(&from[..end]);
        rest = &from[end..];
    }
    words.push(rest);
    (words, numbers)
}

/// Whether the number at `at` of a line can be the page's: it follows the word
/// for page, or the line has no other words than such as "3 of 4" has. So
/// the "Week 3" that begins the third page is not taken for one.
fn counts_pages(words: &[&str], at: usize) -> bool {
    const PAGE: [&str; 4] = ["page", "p", "sida", "sid"];
    let split = |text: &str| -> Vec<String> {
        text.split(|c: char| !c.is_alphabetic())
            .filter(|word| !word.is_empty())
            .map(str::to_lowercase)
            .collect()
    };
    let before = split(words[at]);
    before
        .last()
        .is_some_and(|word| PAGE.contains(&word.as_str()))
        || words
            .iter()
            .flat_map(|text| split(text))
            .all(|word| PAGE.contains(&word.as_str()) || word == "of" || word == "av")
}

/// How far a number is from the number of the page it is on.
fn offset(number: &str, page: usize) -> Option<i64> {
    number
        .parse::<i64>()
        .ok()?
        .checked_sub(i64::try_from(page).ok()?)
}

/// The pages one after the other. Where something was left out between two, a
/// sentence that runs over the break reads on.
fn join(pages: &[Page]) -> String {
    let mut text = String::new();
    let mut before: Option<&Page> = None;
    for page in pages.iter().filter(|page| !page.lines.is_empty()) {
        if let Some(before) = before {
            let cut = before.cut_bottom || page.cut_top;
            let runs_on = cut
                && before
                    .lines
                    .last()
                    .is_some_and(|line| !line.ends_with(['.', '!', '?', ':']))
                && page.lines[0].starts_with(char::is_lowercase);
            text.push_str(if runs_on { "\n" } else { "\n\n" });
        }
        text.push_str(&page.lines.join("\n"));
        before = Some(page);
    }
    text
}
