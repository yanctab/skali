//! Word and ODT files, read by pandoc: to a tree of the document, which is
//! tidied, and from the tree to Markdown.

use std::io::{Cursor, Read, Write};
use std::path::Path;

use skali_module_api::serde_json::{self, json, Value};
use tokio::time::Instant;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use crate::convert::{self, Converted, Converting, Refusal};
use crate::process;

/// The largest part of an archive that is unpacked here, in bytes.
const MOST_PART_BYTES: u64 = 64 * 1024 * 1024;

#[derive(Clone, Copy)]
pub enum Kind {
    Docx,
    Odt,
}

/// What the pandoc that reads a file exits with when its heap is full.
const OUT_OF_HEAP: i32 = 251;

/// What the file `bytes` says. The title is the document's own if it has one,
/// else `stem`, the file's name.
pub async fn convert(
    converting: &Converting,
    kind: Kind,
    stem: &str,
    bytes: &[u8],
) -> Result<Converted, Refusal> {
    let opened = match kind {
        Kind::Docx => open_docx(bytes)?,
        Kind::Odt => open_odt(bytes)?,
    };
    let format = match kind {
        Kind::Docx => "docx",
        Kind::Odt => "odt",
    };
    let pandoc = Pandoc {
        program: &converting.pandoc,
        memory_mb: converting.memory_mb,
        deadline: process::deadline(converting.time),
    };
    let tree = pandoc
        .run(&["-f", format, "-t", "json"], &opened.bytes)
        .await?;
    let mut tree: Value = serde_json::from_slice(&tree).map_err(|_| Refusal::Unreadable)?;
    let styled = words(&tree["meta"]["title"]);
    let title = [styled, opened.styled, opened.property]
        .into_iter()
        .map(|title| title.split_whitespace().collect::<Vec<_>>().join(" "))
        .find(|title| !title.is_empty());
    tidy(&mut tree, title.as_deref());
    let written = pandoc
        .run(
            &["-f", "json", "-t", "gfm-raw_html", "--wrap=none"],
            tree.to_string().as_bytes(),
        )
        .await?;
    // Between two lists that follow each other, pandoc writes a space of its
    // own where it may not write HTML
    let written = convert::utf8(&written)?.replace("\n&nbsp;\n", "");
    let (_, markdown) = convert::cleaned(&written);
    Ok(Converted {
        title: title.unwrap_or_else(|| stem.to_string()),
        markdown,
    })
}

/// The pandoc of one conversion.
struct Pandoc<'a> {
    program: &'a Path,
    memory_mb: u32,
    deadline: Instant,
}

impl Pandoc<'_> {
    /// Runs pandoc, which `--sandbox` keeps from reading other files and the
    /// network.
    async fn run(&self, args: &[&str], input: &[u8]) -> Result<Vec<u8>, Refusal> {
        let memory = format!("-M{}M", self.memory_mb);
        let mut all = vec!["+RTS", &memory, "-RTS", "--sandbox"];
        all.extend(args);
        process::run(self.program, &all, input, self.deadline)
            .await
            .map_err(|failed| match failed {
                process::Failed::Missing => Refusal::NoConverter,
                process::Failed::TooSlow => Refusal::TooSlow,
                process::Failed::TooMuch => Refusal::TextTooLarge,
                // A signal is how the system stops a program that takes its
                // memory
                process::Failed::Status(Some(OUT_OF_HEAP) | None) => Refusal::OutOfMemory,
                process::Failed::Status(_) => Refusal::Unreadable,
            })
    }
}

/// A file as it is handed to pandoc, and what it says of its own title, which
/// pandoc does not tell.
struct Opened {
    bytes: Vec<u8>,
    /// The paragraph in the style of a title.
    styled: String,
    /// The title among the file's properties.
    property: String,
}

type Archive<'a> = ZipArchive<Cursor<&'a [u8]>>;

fn archive(bytes: &[u8]) -> Result<Archive<'_>, Refusal> {
    ZipArchive::new(Cursor::new(bytes)).map_err(|_| Refusal::Unreadable)
}

/// The XML of a part of the archive, if it has it.
fn part(archive: &mut Archive, name: &str) -> Result<Option<String>, Refusal> {
    let Ok(file) = archive.by_name(name) else {
        return Ok(None);
    };
    let mut text = String::new();
    file.take(MOST_PART_BYTES + 1)
        .read_to_string(&mut text)
        .map_err(|_| Refusal::Unreadable)?;
    if text.len() as u64 > MOST_PART_BYTES {
        return Err(Refusal::TextTooLarge);
    }
    Ok(Some(text))
}

fn xml(text: &str) -> Result<roxmltree::Document<'_>, Refusal> {
    roxmltree::Document::parse(text).map_err(|_| Refusal::Unreadable)
}

/// The `title` among the properties in the part `name`.
fn property(archive: &mut Archive, name: &str) -> Result<String, Refusal> {
    let Some(text) = part(archive, name)? else {
        return Ok(String::new());
    };
    let title = xml(&text)?
        .descendants()
        .find(|node| node.tag_name().name() == "title")
        .and_then(|node| node.text().map(str::to_string));
    Ok(title.unwrap_or_default())
}

fn open_docx(bytes: &[u8]) -> Result<Opened, Refusal> {
    let mut archive = archive(bytes)?;
    Ok(Opened {
        property: property(&mut archive, "docProps/core.xml")?,
        bytes: bytes.to_vec(),
        styled: String::new(),
    })
}

/// An ODT file, with the header rows of its tables as rows like the others:
/// pandoc leaves out a header row altogether. And with nothing underlined:
/// pandoc reads an underline of ODT as italics, which the tree cannot tell
/// from real ones.
fn open_odt(bytes: &[u8]) -> Result<Opened, Refusal> {
    let mut archive = archive(bytes)?;
    let content = part(&mut archive, "content.xml")?.ok_or(Refusal::Unreadable)?;
    let styled = styled_title(&xml(&content)?);
    let property = property(&mut archive, "meta.xml")?;
    let mut changed = Vec::new();
    let rows = not_underlined(&content)
        .replace("<table:table-header-rows>", "")
        .replace("</table:table-header-rows>", "");
    if rows != content {
        changed.push(("content.xml", rows));
    }
    if let Some(styles) = part(&mut archive, "styles.xml")? {
        let plain = not_underlined(&styles);
        if plain != styles {
            changed.push(("styles.xml", plain));
        }
    }
    let bytes = if changed.is_empty() {
        bytes.to_vec()
    } else {
        rewritten(&mut archive, &changed).map_err(|_| Refusal::Unreadable)?
    };
    Ok(Opened {
        bytes,
        styled,
        property,
    })
}

/// The XML of a part of an ODT file, with every underline in it turned off.
fn not_underlined(xml: &str) -> String {
    const UNDERLINE: &str = "style:text-underline-style=\"";
    let mut parts = xml.split(UNDERLINE);
    let mut plain = parts.next().unwrap_or_default().to_string();
    for part in parts {
        plain.push_str(UNDERLINE);
        match part.split_once('"') {
            Some((_, after)) => {
                plain.push_str("none\"");
                plain.push_str(after);
            }
            None => plain.push_str(part),
        }
    }
    plain
}

/// The first paragraph of an ODT file in the style "Title", or in a style of
/// its own that is made from it.
fn styled_title(content: &roxmltree::Document) -> String {
    let named = |node: &roxmltree::Node, name: &str| {
        node.attributes()
            .find(|attribute| attribute.name() == name)
            .map(|attribute| attribute.value().to_string())
    };
    let mut titles = vec!["Title".to_string()];
    titles.extend(
        content
            .descendants()
            .filter(|node| named(node, "parent-style-name").as_deref() == Some("Title"))
            .filter_map(|node| named(&node, "name")),
    );
    content
        .descendants()
        .find(|node| {
            node.tag_name().name() == "p"
                && named(node, "style-name").is_some_and(|style| titles.contains(&style))
        })
        .map(|node| {
            node.descendants()
                .filter(|node| node.is_text())
                // A footnote's number and text are not the title's
                .filter(|node| !node.ancestors().any(|a| a.tag_name().name() == "note"))
                .filter_map(|node| node.text())
                .collect()
        })
        .unwrap_or_default()
}

/// The archive with the parts in `changed`, each a name and its new text.
fn rewritten(archive: &mut Archive, changed: &[(&str, String)]) -> zip::result::ZipResult<Vec<u8>> {
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let file = archive.by_index_raw(index)?;
        // Under the name as it was read: its bytes need not be valid UTF-8,
        // and a copy of those is a file that is refused
        let own = file.name()?.into_owned();
        if changed.iter().all(|(name, _)| own != *name) {
            writer.raw_copy_file_rename(file, own)?;
        }
    }
    let stored = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    for (name, text) in changed {
        writer.start_file(*name, stored)?;
        writer.write_all(text.as_bytes())?;
    }
    Ok(writer.finish()?.into_inner())
}

/// The words of a part of the tree.
fn words(node: &Value) -> String {
    match node["t"].as_str() {
        Some("Str") => node["c"].as_str().unwrap_or_default().to_string(),
        Some("Space" | "SoftBreak" | "LineBreak") => " ".to_string(),
        Some("Code" | "Math") => node["c"][1].as_str().unwrap_or_default().to_string(),
        // What a footnote says is no part of what refers to it
        Some("Note") => String::new(),
        _ => match node {
            Value::Array(nodes) => nodes.iter().map(words).collect(),
            Value::Object(fields) => fields.values().map(words).collect(),
            _ => String::new(),
        },
    }
}

/// Makes the tree one that Markdown can say all of: the title is not said
/// again, what stands beside the title (such as a subtitle) is kept as text,
/// every table is one of plain rows, footnotes stand where they are referred
/// to, and underlined text is plain.
fn tidy(tree: &mut Value, title: Option<&str>) {
    drop_underlines(tree);
    let meta = tree["meta"].take();
    tree["meta"] = json!({});
    let Some(blocks) = tree["blocks"].as_array_mut() else {
        return;
    };
    // The title is not in the text, so its footnotes are written as text
    let mut beside = Vec::new();
    title_notes(&meta["title"], &mut beside);
    if blocks
        .first()
        .is_some_and(|first| first["t"] == "Para" && title == Some(words(first).trim()))
    {
        title_notes(&blocks.remove(0), &mut beside);
    }
    beside.extend(
        ["subtitle", "author", "date", "abstract"]
            .iter()
            .filter_map(|key| meta.get(key))
            .map(|value| json!({ "t": "Para", "c": joined(value) })),
    );
    blocks.splice(0..0, beside);
    blocks.iter_mut().for_each(plain_tables);
    place_notes(blocks, &mut 0);
}

/// The footnotes in a part of the tree, each as a paragraph.
fn title_notes(node: &Value, notes: &mut Vec<Value>) {
    match node {
        _ if node["t"] == "Note" => notes.push(json!({ "t": "Para", "c": joined(&node["c"]) })),
        Value::Array(nodes) => nodes.iter().for_each(|node| title_notes(node, notes)),
        Value::Object(fields) => fields.values().for_each(|node| title_notes(node, notes)),
        _ => {}
    }
}

/// Writes each footnote right after the block that refers to it, so that it
/// is in the same section: pandoc would write them all at the end of the
/// text. In a list the note stays in its item, and of a table it follows the
/// table. `count` is how many notes came before.
fn place_notes(blocks: &mut Vec<Value>, count: &mut usize) {
    let mut placed = Vec::new();
    for mut block in blocks.drain(..) {
        let mut notes = Vec::new();
        match block["t"].as_str() {
            Some("BulletList") => place_in_items(&mut block["c"], count),
            Some("OrderedList") => place_in_items(&mut block["c"][1], count),
            Some("BlockQuote") => place_in(&mut block["c"], count),
            Some("Div") => place_in(&mut block["c"][1], count),
            _ => mark_notes(&mut block, count, &mut notes),
        }
        placed.push(block);
        placed.append(&mut notes);
    }
    *blocks = placed;
}

fn place_in(blocks: &mut Value, count: &mut usize) {
    if let Value::Array(blocks) = blocks {
        place_notes(blocks, count);
    }
}

fn place_in_items(items: &mut Value, count: &mut usize) {
    if let Value::Array(items) = items {
        items.iter_mut().for_each(|item| place_in(item, count));
    }
}

/// Puts a mark in place of each footnote in a part of the tree, and adds what
/// the footnote says, under the same mark, to `notes`.
fn mark_notes(node: &mut Value, count: &mut usize, notes: &mut Vec<Value>) {
    if node["t"] == "Note" {
        *count += 1;
        // Raw, or pandoc would put backslashes before the brackets
        let raw = |text: String| json!({ "t": "RawInline", "c": ["markdown", text] });
        let mut line = vec![raw(format!("[^{count}]:")), json!({ "t": "Space" })];
        line.extend(joined(&node["c"]));
        notes.push(json!({ "t": "Para", "c": line }));
        *node = raw(format!("[^{count}]"));
        return;
    }
    match node {
        Value::Array(nodes) => nodes
            .iter_mut()
            .for_each(|node| mark_notes(node, count, notes)),
        Value::Object(fields) => fields
            .values_mut()
            .for_each(|node| mark_notes(node, count, notes)),
        _ => {}
    }
}

/// Leaves of underlined text the text only: Markdown has no underline, and
/// pandoc would write it as italics.
fn drop_underlines(node: &mut Value) {
    match node {
        Value::Array(nodes) => {
            let mut kept = Vec::with_capacity(nodes.len());
            for mut node in nodes.drain(..) {
                drop_underlines(&mut node);
                match (
                    node["t"] == "Underline",
                    node.get_mut("c").and_then(Value::as_array_mut),
                ) {
                    (true, Some(within)) => kept.append(within),
                    _ => kept.push(node),
                }
            }
            *nodes = kept;
        }
        Value::Object(fields) => fields.values_mut().for_each(drop_underlines),
        _ => {}
    }
}

/// The text of every paragraph in a part of the tree, as one line.
fn joined(node: &Value) -> Vec<Value> {
    let mut line = Vec::new();
    gather(node, &mut line);
    line
}

fn gather(node: &Value, line: &mut Vec<Value>) {
    let mut add = |inlines: &[Value]| {
        if !line.is_empty() && !inlines.is_empty() {
            line.push(json!({ "t": "Space" }));
        }
        line.extend(inlines.iter().map(|inline| match inline["t"].as_str() {
            Some("SoftBreak" | "LineBreak") => json!({ "t": "Space" }),
            _ => inline.clone(),
        }));
    };
    let written = |value: &Value| value.as_array().cloned().unwrap_or_default();
    match node["t"].as_str() {
        Some("Plain" | "Para" | "MetaInlines") => add(&written(&node["c"])),
        Some("Header") => add(&written(&node["c"][2])),
        Some("CodeBlock") => {
            let code = node["c"][1].as_str().unwrap_or_default().replace('\n', " ");
            add(&[json!({ "t": "Code", "c": [["", [], []], code] })]);
        }
        Some(_) => gather(&node["c"], line),
        None => {
            if let Value::Array(nodes) = node {
                nodes.iter().for_each(|node| gather(node, line));
            }
        }
    }
}

/// Rewrites every table in a part of the tree as rows of one line a cell, the
/// first of them its head. Markdown has no other tables: pandoc would write
/// `[TABLE]` in place of one with more in a cell.
fn plain_tables(node: &mut Value) {
    if node["t"] == "Table" {
        *node = plain_table(&node["c"]);
        return;
    }
    match node {
        Value::Array(nodes) => nodes.iter_mut().for_each(plain_tables),
        Value::Object(fields) => fields.values_mut().for_each(plain_tables),
        _ => {}
    }
}

fn plain_table(table: &Value) -> Value {
    let attributes = json!(["", [], []]);
    let empty = Vec::new();
    let list = |value: &'_ Value| value.as_array().cloned().unwrap_or_default();
    // [attributes, caption, columns, head, bodies, foot]
    let mut rows = list(&table[3][1]);
    for body in table[4].as_array().unwrap_or(&empty) {
        rows.extend(list(&body[2]));
        rows.extend(list(&body[3]));
    }
    rows.extend(list(&table[5][1]));

    // For each column, the rows below that a cell above still covers
    let mut covered: Vec<u64> = Vec::new();
    let mut grid: Vec<Vec<Vec<Value>>> = Vec::new();
    for row in &rows {
        let mut line: Vec<Vec<Value>> = Vec::new();
        // [attributes, alignment, rows spanned, columns spanned, blocks]
        for cell in row[1].as_array().unwrap_or(&empty) {
            while covered.get(line.len()).is_some_and(|below| *below > 0) {
                covered[line.len()] -= 1;
                line.push(Vec::new());
            }
            let below = cell[2].as_u64().unwrap_or(1).saturating_sub(1);
            // No table is this wide: a file that says so is not believed
            let across = cell[3].as_u64().unwrap_or(1).clamp(1, 100);
            for column in 0..across {
                let text = match column {
                    0 => joined(&cell[4]),
                    _ => Vec::new(),
                };
                if covered.len() <= line.len() {
                    covered.resize(line.len() + 1, 0);
                }
                covered[line.len()] = below;
                line.push(text);
            }
        }
        while covered.get(line.len()).is_some_and(|below| *below > 0) {
            covered[line.len()] -= 1;
            line.push(Vec::new());
        }
        if line.iter().any(|cell| !cell.is_empty()) {
            grid.push(line);
        }
    }

    let width = grid.iter().map(Vec::len).max().unwrap_or(0);
    let mut written = grid.into_iter().map(|mut line| {
        line.resize(width, Vec::new());
        let cells: Vec<Value> = line
            .into_iter()
            .map(|text| {
                let block = json!({ "t": "Plain", "c": text });
                json!([attributes, { "t": "AlignDefault" }, 1, 1, [block]])
            })
            .collect();
        json!([attributes, cells])
    });
    let mut blocks = list(&table[1][1]);
    if let Some(head) = written.next() {
        let column = json!([{ "t": "AlignDefault" }, { "t": "ColWidthDefault" }]);
        let body = json!([attributes, 0, [], written.collect::<Vec<_>>()]);
        blocks.push(json!({ "t": "Table", "c": [
            attributes,
            [null, []],
            vec![column; width],
            [attributes, [head]],
            [body],
            [attributes, []],
        ] }));
    }
    json!({ "t": "Div", "c": [attributes, blocks] })
}
