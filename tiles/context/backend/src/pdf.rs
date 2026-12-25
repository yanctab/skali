//! PDF files, read by poppler: the text by pdftotext, which knows nothing of
//! headings and tables, and the title by pdfinfo.

use std::path::Path;

use tokio::time::Instant;

use crate::convert::{Converted, Converting, Refusal};
use crate::process;
use crate::running::without_running_lines;

/// What the file `bytes` says, as Markdown. The title is the document's own
/// if it has one, else `stem`, the file's name.
pub async fn convert(
    converting: &Converting,
    stem: &str,
    bytes: &[u8],
) -> Result<Converted, Refusal> {
    let poppler = Poppler {
        memory_mb: converting.memory_mb,
        deadline: process::deadline(converting.time),
    };
    let info = poppler
        .run(&converting.pdfinfo, &["-enc", "UTF-8", "-"], bytes)
        .await?;
    let text = poppler
        .run(&converting.pdftotext, &["-enc", "UTF-8", "-", "-"], bytes)
        .await?;
    let text = without_running_lines(&String::from_utf8_lossy(&text));
    let markdown = markdown(&text);
    if markdown.is_empty() {
        return Err(Refusal::Scanned);
    }
    Ok(Converted {
        title: title(&String::from_utf8_lossy(&info)).unwrap_or_else(|| stem.to_string()),
        markdown,
    })
}

/// The programs of poppler in one conversion.
struct Poppler {
    memory_mb: u32,
    deadline: Instant,
}

impl Poppler {
    /// Runs one of them. It has no limit of its own on its memory, so it is
    /// started by `prlimit`, which sets one and becomes the program.
    async fn run(&self, program: &Path, args: &[&str], input: &[u8]) -> Result<Vec<u8>, Refusal> {
        let program = program.to_str().ok_or(Refusal::NoConverter)?;
        let memory = format!("--as={}", u64::from(self.memory_mb) * 1024 * 1024);
        let mut all = vec![memory.as_str(), "--", program];
        all.extend(args);
        process::run(Path::new("prlimit"), &all, input, self.deadline)
            .await
            .map_err(|failed| match failed {
                process::Failed::Missing => Refusal::NoConverter,
                // What `prlimit` exits with when it cannot start the program
                process::Failed::Status(Some(126 | 127)) => Refusal::NoConverter,
                process::Failed::TooSlow => Refusal::TooSlow,
                process::Failed::TooMuch => Refusal::TextTooLarge,
                // A signal is how a program ends that cannot have the memory
                // it asks for
                process::Failed::Status(None) => Refusal::OutOfMemory,
                process::Failed::Status(_) => Refusal::Unreadable,
            })
    }
}

/// The title among what pdfinfo says of a file.
fn title(info: &str) -> Option<String> {
    let title = info.lines().find_map(|line| line.strip_prefix("Title:"))?;
    let words: Vec<&str> = title
        .split(|c: char| c.is_whitespace() || c.is_control())
        .filter(|word| !word.is_empty())
        .collect();
    Some(words.join(" ")).filter(|title| !title.is_empty())
}

/// The plain text as Markdown that says the same, with what Markdown would read as a mark written as itself.
fn markdown(text: &str) -> String {
    let text = text.replace('\r', "\n");
    let mut markdown = String::new();
    let mut gap = false;
    for line in text.lines() {
        // Indented text is code to Markdown, and spaces at the end a break
        let line = line.replace(|c: char| c.is_control() && c != '\t', "");
        let line = line.trim();
        if line.is_empty() {
            gap = !markdown.is_empty();
            continue;
        }
        if gap {
            markdown.push('\n');
            gap = false;
        }
        escape(line, &mut markdown);
        markdown.push('\n');
    }
    markdown
}

/// Adds a line of plain text, with a backslash before what would be a mark.
fn escape(line: &str, markdown: &mut String) {
    // What makes a heading, quote, list, table or rule of a line
    if line.starts_with(['#', '>', '-', '+', '=', '|', ':']) {
        markdown.push('\\');
    }
    // The dot or bracket that would make a numbered list
    let digits = line.len() - line.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    let numbered = (digits > 0 && line[digits..].starts_with(['.', ')'])).then_some(digits);
    let mut before = None;
    for (at, mark) in line.char_indices() {
        let next = line[at + mark.len_utf8()..].chars().next();
        let word = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
        let escaped = match mark {
            '\\' | '`' | '*' | '[' | '~' => true,
            // Within a word it marks nothing, and addresses have it
            '_' => !(word(before) && word(next)),
            // A tag or an address in angle brackets
            '<' => next.is_some_and(|c| !c.is_whitespace()),
            '&' => entity(&line[at + 1..]),
            _ => Some(at) == numbered,
        };
        if escaped {
            markdown.push('\\');
        }
        markdown.push(mark);
        before = Some(mark);
    }
}

/// Whether what follows a `&` makes it stand for another character.
fn entity(rest: &str) -> bool {
    let name = rest.trim_start_matches('#');
    let after = name.trim_start_matches(|c: char| c.is_ascii_alphanumeric());
    after.len() < name.len() && after.starts_with(';')
}
