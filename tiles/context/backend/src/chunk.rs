//! A page in the pieces that search finds.

/// A part of a page: what comes before the first heading, or a heading's
/// text up to the next one.
#[derive(Debug, PartialEq, Eq)]
pub struct Chunk {
    /// The headings it is under, the outermost first.
    pub headings: Vec<String>,
    pub body: String,
}

/// The most bytes of a chunk's body, and of a heading. Postgres refuses a
/// search index over 1 MB, which a long text in one chunk would make.
const MOST_BODY: usize = 20_000;
const MOST_HEADING: usize = 1_000;

/// Splits a page's Markdown at its `##` and `###` headings, and a part that is
/// still too long at a paragraph, else at a line, else between words.
pub fn chunks(markdown: &str) -> Vec<Chunk> {
    let mut chunks = Vec::new();
    let mut headings: Vec<String> = Vec::new();
    let mut body = Vec::new();
    // The `##` heading that a `###` is under
    let mut outer: Option<&str> = None;
    for line in markdown.lines() {
        let inner = line.strip_prefix("### ");
        let heading = line.strip_prefix("## ").or(inner);
        let Some(heading) = heading.filter(|heading| heading.len() <= MOST_HEADING) else {
            body.push(line);
            continue;
        };
        push(&mut chunks, &headings, &body);
        body.clear();
        if inner.is_none() {
            outer = Some(heading);
        }
        headings = outer.into_iter().chain(inner).map(str::to_string).collect();
    }
    push(&mut chunks, &headings, &body);
    // A page without text is found by its title
    if chunks.is_empty() {
        chunks.push(Chunk {
            headings: Vec::new(),
            body: String::new(),
        });
    }
    chunks
}

/// Adds the chunk, unless it would say nothing.
fn push(chunks: &mut Vec<Chunk>, headings: &[String], body: &[&str]) {
    let body = body.join("\n");
    let body = body.trim();
    if headings.is_empty() && body.is_empty() {
        return;
    }
    chunks.extend(pieces(body).into_iter().map(|body| Chunk {
        headings: headings.to_vec(),
        body: body.to_string(),
    }));
}

/// The text in pieces of at most [`MOST_BODY`] bytes.
fn pieces(mut text: &str) -> Vec<&str> {
    let mut pieces = Vec::new();
    while text.len() > MOST_BODY {
        let mut end = MOST_BODY;
        while !text.is_char_boundary(end) {
            end -= 1;
        }
        let within = &text[..end];
        let cut = within
            .rfind("\n\n")
            .or_else(|| within.rfind('\n'))
            .or_else(|| within.rfind(' '))
            .filter(|cut| *cut > 0)
            .unwrap_or(end);
        pieces.push(text[..cut].trim_end());
        text = text[cut..].trim_start();
    }
    pieces.push(text);
    pieces
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_part_is_split_at_a_paragraph() {
        let paragraph = "bananas\n".repeat(MOST_BODY / 12);
        let paragraph = paragraph.trim_end();
        let split = chunks(&format!("## Fruit\n\n{paragraph}\n\n{paragraph}"));
        let piece = Chunk {
            headings: vec!["Fruit".to_string()],
            body: paragraph.to_string(),
        };
        assert_eq!(split.len(), 2);
        assert!(split.iter().all(|chunk| *chunk == piece));
    }
}
