//! A page in the pieces that search finds.

/// A part of a page: what comes before the first heading, or a heading's
/// text up to the next one.
#[derive(Debug, PartialEq, Eq)]
pub struct Chunk {
    /// The headings it is under, the outermost first.
    pub headings: Vec<String>,
    pub body: String,
}

/// Splits a page's Markdown at its `##` and `###` headings.
pub fn chunks(markdown: &str) -> Vec<Chunk> {
    let mut chunks = Vec::new();
    let mut headings: Vec<String> = Vec::new();
    let mut body = Vec::new();
    // The `##` heading that a `###` is under
    let mut outer: Option<&str> = None;
    for line in markdown.lines() {
        let inner = line.strip_prefix("### ");
        let Some(heading) = line.strip_prefix("## ").or(inner) else {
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
    let body = body.join("\n").trim().to_string();
    if !headings.is_empty() || !body.is_empty() {
        chunks.push(Chunk {
            headings: headings.to_vec(),
            body,
        });
    }
}
