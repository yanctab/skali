//! From an uploaded file to the Markdown the library holds.

use std::ops::Range;
use std::path::PathBuf;
use std::time::Duration;

use pulldown_cmark::{Event, HeadingLevel, LinkType, Options, Parser, Tag, TagEnd};
use skali_module_api::serde::Serialize;
use tokio::sync::SemaphorePermit;

use crate::office::{self, Kind};
use crate::pdf;
use crate::process::Queue;

/// How files that another program reads are converted.
#[derive(Debug, Clone)]
pub struct Converting {
    /// The pandoc that reads Word and ODT files.
    pub pandoc: PathBuf,
    /// The pdftotext that reads PDF files.
    pub pdftotext: PathBuf,
    /// The pdfinfo that reads the title of a PDF file.
    pub pdfinfo: PathBuf,
    /// The most memory pandoc, or a program of poppler, may use, in MiB.
    pub memory_mb: u32,
    /// The longest a conversion may take.
    pub time: Duration,
    /// The longest a conversion waits for the one before it.
    pub wait: Duration,
}

impl Default for Converting {
    fn default() -> Converting {
        Converting {
            pandoc: PathBuf::from("pandoc"),
            pdftotext: PathBuf::from("pdftotext"),
            pdfinfo: PathBuf::from("pdfinfo"),
            memory_mb: 512,
            time: Duration::from_secs(60),
            wait: Duration::from_secs(30),
        }
    }
}

/// The converter of a running program: how it converts, and whose turn it is.
pub struct Converter {
    converting: Converting,
    queue: Queue,
}

impl Converter {
    pub fn new(converting: Converting) -> Converter {
        Converter {
            converting,
            queue: Queue::default(),
        }
    }
}

/// What a file says.
#[derive(Debug, Serialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Converted {
    /// The title to suggest: the document's own, or else the file's name.
    pub title: String,
    pub markdown: String,
}

/// The largest file, and the most text a document may hold, in bytes.
pub const MOST_FILE_BYTES: usize = 20 * 1024 * 1024;
pub const MOST_TEXT_BYTES: usize = 1024 * 1024;

/// Why a file cannot be used.
#[derive(Debug)]
pub enum Refusal {
    WrongType,
    NotUtf8,
    /// The content is not of the file's type.
    Unreadable,
    /// A PDF of pictures only, as a scanned page is.
    Scanned,
    TextTooLarge,
    TooSlow,
    OutOfMemory,
    Busy,
    /// The server lacks the program that reads the file.
    NoConverter,
}

impl Refusal {
    /// The code the page explains it by.
    pub fn reason(&self) -> &'static str {
        match self {
            Refusal::WrongType => "file_type_unknown",
            Refusal::NotUtf8 => "file_not_utf8",
            Refusal::Unreadable => "file_unreadable",
            Refusal::Scanned => "file_scanned",
            Refusal::TextTooLarge => "text_too_large",
            Refusal::NoConverter => "converter_missing",
            Refusal::Busy => "converter_busy",
            Refusal::TooSlow => "conversion_too_slow",
            Refusal::OutOfMemory => "conversion_out_of_memory",
        }
    }
}

/// The file `bytes`, of the type that the extension of `name` says.
pub async fn convert(
    converter: &Converter,
    name: &str,
    bytes: &[u8],
) -> Result<Converted, Refusal> {
    let (stem, extension) = name.rsplit_once('.').ok_or(Refusal::WrongType)?;
    let converted = match extension.to_ascii_lowercase().as_str() {
        "md" => {
            let (title, markdown) = cleaned(utf8(bytes)?);
            Converted {
                title: title.unwrap_or_else(|| stem.to_string()),
                markdown,
            }
        }
        "txt" => Converted {
            title: stem.to_string(),
            markdown: utf8(bytes)?.to_string(),
        },
        "docx" => {
            let _turn = turn(converter).await?;
            office::convert(&converter.converting, Kind::Docx, stem, bytes).await?
        }
        "odt" => {
            let _turn = turn(converter).await?;
            office::convert(&converter.converting, Kind::Odt, stem, bytes).await?
        }
        "pdf" => {
            let _turn = turn(converter).await?;
            pdf::convert(&converter.converting, stem, bytes).await?
        }
        _ => return Err(Refusal::WrongType),
    };
    if converted.markdown.len() > MOST_TEXT_BYTES {
        return Err(Refusal::TextTooLarge);
    }
    Ok(converted)
}

/// The turn of a file that another program reads, which lasts as long as it
/// is held.
async fn turn(converter: &Converter) -> Result<SemaphorePermit<'_>, Refusal> {
    let turn = converter.queue.turn(converter.converting.wait).await;
    turn.ok_or(Refusal::Busy)
}

/// The text of a file that is to be UTF-8.
pub fn utf8(bytes: &[u8]) -> Result<&str, Refusal> {
    let text = std::str::from_utf8(bytes).map_err(|_| Refusal::NotUtf8)?;
    // The database holds no NUL, and no text has one
    if text.contains('\0') {
        return Err(Refusal::Unreadable);
    }
    // The mark some programs start a UTF-8 file with is no text
    Ok(text.strip_prefix('\u{feff}').unwrap_or(text))
}

/// Whether a link leads to a person rather than a page.
fn contact(address: &str) -> bool {
    let address = address.to_ascii_lowercase();
    address.starts_with("mailto:") || address.starts_with("tel:")
}

/// A part of the text and what is written in its place.
type Edit = (Range<usize>, String);

/// The text as written, but with headings one level down, only the text of
/// contact links, and without images and raw HTML. Also the first `#`
/// heading, which is the document's title.
pub fn cleaned(text: &str) -> (Option<String>, String) {
    // Without footnotes, a note of one link would be read as a reference
    // definition and keep the link
    let options = Options::ENABLE_TABLES
        | Options::ENABLE_FOOTNOTES
        | Options::ENABLE_YAML_STYLE_METADATA_BLOCKS;
    let parser = Parser::new_ext(text, options);
    let mut edits: Vec<Edit> = parser
        .reference_definitions()
        .iter()
        .filter(|(_, definition)| contact(&definition.dest))
        .map(|(_, definition)| (definition.span.clone(), String::new()))
        .collect();
    let mut title: Option<String> = None;
    let mut in_title = false;
    // The contact links and underlined headings that are being read, a link
    // inside its heading, and where the text of each is
    let mut opened: Vec<(Range<usize>, Range<usize>)> = Vec::new();
    for (event, range) in parser.into_offset_iter() {
        if matches!(event, Event::End(TagEnd::Heading(_))) {
            in_title = false;
        }
        match &event {
            Event::End(TagEnd::Link | TagEnd::Heading(_))
                if opened.last().is_some_and(|(outer, _)| *outer == range) =>
            {
                let (outer, inner) = opened.pop().expect("checked above");
                let end = outer.start + text[outer.clone()].trim_end().len();
                // A link without text goes whole
                let inner = match inner.start == inner.end {
                    true => end..end,
                    false => inner,
                };
                if text[outer.clone()].starts_with(['[', '<']) {
                    edits.push((outer.start..inner.start, String::new()));
                }
                edits.push((inner.end..end, String::new()));
                continue;
            }
            _ => {}
        }
        for (_, inner) in &mut opened {
            if inner.start == inner.end {
                *inner = range.clone();
            } else {
                inner.end = inner.end.max(range.end);
            }
        }
        match event {
            Event::Start(Tag::Heading { level, .. }) => {
                in_title = level == HeadingLevel::H1 && title.is_none();
                if in_title {
                    title = Some(String::new());
                }
                match text[range.clone()].find('#') {
                    // `# Heading`
                    Some(mark) if text[range.clone()][..mark].trim().is_empty() => {
                        if level != HeadingLevel::H6 {
                            let mark = range.start + mark;
                            edits.push((mark..mark, "#".to_string()));
                        }
                    }
                    // A heading with a line under it is written with marks
                    _ => {
                        let mark = if level == HeadingLevel::H1 {
                            "## "
                        } else {
                            "### "
                        };
                        edits.push((range.start..range.start, mark.to_string()));
                        opened.push((range.clone(), 0..0));
                    }
                }
            }
            Event::Start(Tag::Link { dest_url, .. }) if contact(&dest_url) => {
                opened.push((range, 0..0));
            }
            // An e-mail address between angle brackets has no `mailto:`
            Event::Start(Tag::Link {
                link_type: LinkType::Email,
                ..
            }) => {
                opened.push((range, 0..0));
            }
            Event::Start(Tag::Image { .. } | Tag::HtmlBlock) | Event::InlineHtml(_) => {
                edits.push((range, String::new()));
            }
            Event::Text(words) | Event::Code(words) if in_title => {
                title.get_or_insert_with(String::new).push_str(&words);
            }
            _ => {}
        }
    }
    let title = title
        .map(|title| title.trim().to_string())
        .filter(|title| !title.is_empty());
    (title, edited(text, edits))
}

/// The text with the edits made. An edit inside a part that another takes
/// away is left.
fn edited(text: &str, mut edits: Vec<Edit>) -> String {
    edits.sort_by_key(|(range, _)| (range.start, range.end));
    let mut result = String::new();
    let mut done = 0;
    for (range, written) in edits {
        if range.start < done {
            continue;
        }
        result.push_str(&text[done..range.start]);
        result.push_str(&written);
        done = range.end;
    }
    result.push_str(&text[done..]);
    result
}
