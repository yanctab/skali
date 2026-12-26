//! Word and ODT files, converted by pandoc, and PDF files, by pdftotext.
//!
//! `fixtures/example-club-rules.docx` and `.odt` were written from Markdown by pandoc and
//! saved again by LibreOffice, and `example-club-notes.*` likewise;
//! `example-club-kit.*` by LibreOffice from HTML.
//! Older versions of pandoc write other Markdown, so the tests read what it
//! says and not how it is written.

use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::time::Duration;

use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};
use skali_testing::{json, record_logs, run, Answer, TestApp};
use tile_context::Converting;
use zip::write::SimpleFileOptions;
use zip::ZipWriter;

/// Uploads a file to be converted, as an admin.
async fn convert(app: &TestApp, name: &str, bytes: impl Into<Vec<u8>>) -> Answer {
    let admin = app.admin().await;
    let path = format!("/admin/documents/convert?name={name}");
    app.post_file(&admin, &path, bytes.into()).await
}

/// What the Markdown says, one line for each heading, paragraph, list item,
/// table row, footnote, link, image and piece of HTML.
fn outline(markdown: &str) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let mut text = String::new();
    let mut links: Vec<String> = Vec::new();
    let mut kind = String::new();
    let mut depth = 0;
    let mut flush = |kind: &str, text: &mut String, links: &mut Vec<String>| {
        let words = text.split_whitespace().collect::<Vec<_>>().join(" ");
        if !words.is_empty() {
            lines.push(format!("{kind} {words}"));
        }
        lines.append(links);
        text.clear();
    };
    let mut in_note = false;
    let options = Options::ENABLE_TABLES | Options::ENABLE_FOOTNOTES;
    for event in Parser::new_ext(markdown, options) {
        match event {
            Event::Start(Tag::FootnoteDefinition(label)) => {
                flush(&kind, &mut text, &mut links);
                kind = format!("note{label}");
                in_note = true;
            }
            Event::End(TagEnd::FootnoteDefinition) => in_note = false,
            Event::FootnoteReference(label) => text.push_str(&format!("[{label}]")),
            Event::Start(Tag::Heading { level, .. }) => kind = level.to_string(),
            Event::Start(Tag::Paragraph) if depth == 0 && !in_note => kind = "p".to_string(),
            Event::Start(Tag::List(_)) => {
                flush(&kind, &mut text, &mut links);
                depth += 1;
            }
            Event::Start(Tag::Item) => kind = format!("li{depth}"),
            Event::End(TagEnd::Item) => flush(&kind, &mut text, &mut links),
            Event::End(TagEnd::List(_)) => depth -= 1,
            Event::Start(Tag::TableHead | Tag::TableRow) => kind = "row".to_string(),
            Event::End(TagEnd::TableCell) => text.push_str(" | "),
            Event::End(
                TagEnd::Heading(_) | TagEnd::Paragraph | TagEnd::TableHead | TagEnd::TableRow,
            ) => flush(&kind, &mut text, &mut links),
            Event::Start(Tag::Link { dest_url, .. }) => links.push(format!("link {dest_url}")),
            Event::Start(Tag::Image { dest_url, .. }) => links.push(format!("image {dest_url}")),
            Event::Html(html) | Event::InlineHtml(html) => links.push(format!("html {html}")),
            Event::Text(words) | Event::Code(words) => text.push_str(&words),
            Event::SoftBreak | Event::HardBreak => text.push(' '),
            _ => {}
        }
    }
    lines
}

/// The title and the outline of a file.
async fn read(name: &str, bytes: &[u8]) -> (String, Vec<String>) {
    let app = TestApp::new(tile_context::module()).await;
    let answer = convert(&app, name, bytes).await;
    assert_eq!(answer.status, 200, "{}", answer.body);
    (
        answer.body["title"].as_str().unwrap().to_string(),
        outline(answer.body["markdown"].as_str().unwrap()),
    )
}

const RULES: [&str; 15] = [
    "p Adopted by the board",
    "h2 Membership",
    "p Mail the office, ring us or see the site.",
    "link https://club.example/rules",
    "p logo",
    "h3 Fees",
    "li1 Juniors",
    "li2 Under ten",
    "li1 Seniors",
    "li1 Pay",
    "li1 Play",
    "row Member | Fee |",
    "row Junior | 100 per half year |",
    "row Senior | 200 |",
    "p Text typed as bold stays text.",
];

#[test]
fn a_word_file_gives_its_text_and_title_by_the_rules() {
    run(async {
        let file = include_bytes!("fixtures/example-club-rules.docx");
        let (title, outline) = read("rules.docx", file).await;
        assert_eq!(
            (title.as_str(), outline),
            ("Example Club rules", RULES.map(String::from).to_vec())
        );
    });
}

#[test]
fn an_odt_file_gives_its_text_and_title_by_the_rules() {
    run(async {
        let file = include_bytes!("fixtures/example-club-rules.odt");
        let (title, outline) = read("rules.ODT", file).await;
        assert_eq!(
            (title.as_str(), outline),
            ("Example Club rules", RULES.map(String::from).to_vec())
        );
    });
}

/// Another file in the archive, such as a picture, whose name says that it is
/// UTF-8 and is not: the document itself can still be read.
#[test]
fn an_odt_file_with_an_unreadable_name_inside_is_read() {
    let file = include_bytes!("fixtures/example-club-rules.odt");
    let mut writer = ZipWriter::new_append(Cursor::new(file.to_vec())).unwrap();
    writer
        .start_file("Pictures/\u{e9}.txt", SimpleFileOptions::default())
        .unwrap();
    let mut bytes = writer.finish().unwrap().into_inner();
    let name = "Pictures/\u{e9}.txt".as_bytes();
    let places: Vec<usize> = (0..bytes.len() - name.len())
        .filter(|at| bytes[*at..].starts_with(name))
        .collect();
    assert_eq!(places.len(), 2, "the entry's own header and the directory");
    for at in places {
        bytes[at + 9..at + 11].copy_from_slice(b"\xff\xfe");
    }
    run(async {
        let (title, outline) = read("rules.odt", &bytes).await;
        assert_eq!(
            (title.as_str(), outline),
            ("Example Club rules", RULES.map(String::from).to_vec())
        );
    });
}

/// A table whose cells hold two paragraphs, a list, and one that spans two
/// columns: every word of it is kept, and the title is the file's property,
/// which the text does not repeat.
#[test]
fn a_table_with_paragraphs_lists_and_merged_cells_keeps_its_rows() {
    run(async {
        let files: [(&str, &[u8]); 2] = [
            ("kit.docx", include_bytes!("fixtures/example-club-kit.docx")),
            ("kit.odt", include_bytes!("fixtures/example-club-kit.odt")),
        ];
        for (name, file) in files {
            let (title, outline) = read(name, file).await;
            let rows: Vec<&String> = outline.iter().filter(|l| l.starts_with("row ")).collect();
            assert_eq!(
                (title.as_str(), rows, outline[0] != "p Example Club rules"),
                (
                    "Example Club rules",
                    vec![
                        &"row Member | Fee |".to_string(),
                        &"row Junior under 18 | 100 |".to_string(),
                        &"row All pay | |".to_string(),
                    ],
                    true
                ),
                "{name}"
            );
        }
    });
}

/// A title, a heading, a paragraph, a list item and a table cell, each with a
/// footnote: a note is written where its reference is, not after the last
/// heading. The title takes none of its note's words.
#[test]
fn a_footnote_is_written_right_after_what_refers_to_it() {
    run(async {
        let files: [(&str, &[u8]); 2] = [
            (
                "notes.docx",
                include_bytes!("fixtures/example-club-notes.docx"),
            ),
            (
                "notes.odt",
                include_bytes!("fixtures/example-club-notes.odt"),
            ),
        ];
        for (name, file) in files {
            let (title, outline) = read(name, file).await;
            assert_eq!(
                (title.as_str(), outline),
                (
                    "Example Club guide",
                    [
                        "p For members.",
                        "h3 Fees[1]",
                        "note1 Set yearly.",
                        "p The fee is due.[2] Pay it in time and early.",
                        "note2 In March. Or in April.",
                        "p Read the rules.",
                        "link https://club.example/rules",
                        "li1 Juniors[3]",
                        "note3 Under 18.",
                        "li1 Seniors",
                        "row Member | Fee[4] |",
                        "row Junior | 100 |",
                        "note4 Per year.",
                        "h3 Keys",
                        "p Ask the board.",
                    ]
                    .map(String::from)
                    .to_vec()
                ),
                "{name}"
            );
        }
    });
}

/// The fixtures' underlined words, one of them a link, are not italic; what
/// the file has in italics stays so.
#[test]
fn underlined_text_does_not_become_italic() {
    run(async {
        let app = TestApp::new(tile_context::module()).await;
        let files: [(&str, &[u8]); 2] = [
            (
                "notes.docx",
                include_bytes!("fixtures/example-club-notes.docx"),
            ),
            (
                "notes.odt",
                include_bytes!("fixtures/example-club-notes.odt"),
            ),
        ];
        for (name, file) in files {
            let answer = convert(&app, name, file).await;
            let markdown = answer.body["markdown"].as_str().unwrap();
            let mut italic = Vec::new();
            let mut within = false;
            for event in Parser::new_ext(markdown, marks()) {
                match event {
                    Event::Start(Tag::Emphasis) => within = true,
                    Event::End(TagEnd::Emphasis) => within = false,
                    Event::Text(words) if within => italic.push(words.to_string()),
                    _ => {}
                }
            }
            assert_eq!(italic, ["early", "March"], "{name}");
        }
    });
}

fn refused(answer: &Answer) -> (u16, &str) {
    (answer.status, answer.body["reason"].as_str().unwrap_or(""))
}

#[test]
fn a_file_that_is_broken_or_not_of_its_type_is_refused_as_unreadable() {
    run(async {
        let app = TestApp::new(tile_context::module()).await;
        let word: &[u8] = include_bytes!("fixtures/example-club-rules.docx");
        let odt: &[u8] = include_bytes!("fixtures/example-club-rules.odt");
        let files = [
            ("cut.docx", &word[..word.len() / 2]),
            ("cut.odt", &odt[..odt.len() / 2]),
            ("text.docx", b"Rules".as_slice()),
            ("text.odt", b"Rules".as_slice()),
            ("odt.docx", odt),
            ("word.odt", word),
        ];
        for (name, bytes) in files {
            let answer = convert(&app, name, bytes).await;
            assert_eq!(refused(&answer), (400, "file_unreadable"), "{name}");
        }
    });
}

/// A folder of its own with a script of `fixtures` in it, to convert in
/// place of pandoc. It goes when this does.
struct StandIn {
    folder: PathBuf,
    program: PathBuf,
}

impl StandIn {
    fn new(script: &str, test: &str) -> StandIn {
        let folder = std::env::temp_dir().join(format!("skali-{test}-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let program = folder.join(script);
        let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures")
            .join(script);
        std::os::unix::fs::symlink(fixture, &program).unwrap();
        StandIn { folder, program }
    }
}

impl Drop for StandIn {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

/// The module with conversion set up otherwise than a program has it.
async fn app_converting(converting: Converting) -> TestApp {
    TestApp::new(tile_context::module_with(converting)).await
}

const SMALL: &[u8] = include_bytes!("fixtures/example-club-rules.docx");

#[test]
fn a_conversion_that_takes_too_long_is_stopped_and_the_next_one_works() {
    run(async {
        let stand_in = StandIn::new("stalls-once.sh", "too-long");
        let app = app_converting(Converting {
            pandoc: stand_in.program.clone(),
            time: Duration::from_secs(5),
            ..Converting::default()
        })
        .await;
        let first = convert(&app, "rules.docx", SMALL).await;
        assert_eq!(refused(&first), (400, "conversion_too_slow"));
        // Stopped and reaped: no process of that number is left
        let pid = std::fs::read_to_string(stand_in.folder.join("pid")).unwrap();
        assert!(!Path::new("/proc").join(pid.trim()).exists());
        assert_eq!(convert(&app, "rules.docx", SMALL).await.status, 200);
    });
}

#[test]
fn a_conversion_that_runs_out_of_memory_is_stopped_and_the_next_one_works() {
    run(async {
        let app = app_converting(Converting {
            memory_mb: 16,
            ..Converting::default()
        })
        .await;
        let long = include_bytes!("fixtures/example-club-long.docx");
        let first = convert(&app, "long.docx", long).await;
        assert_eq!(refused(&first), (400, "conversion_out_of_memory"));
        assert_eq!(convert(&app, "rules.docx", SMALL).await.status, 200);
    });
}

/// Two files converted at once by a pandoc that does not stand for two.
async fn two_at_once(test: &str, wait: Duration) -> [Answer; 2] {
    let stand_in = StandIn::new("one-at-a-time.sh", test);
    let app = app_converting(Converting {
        pandoc: stand_in.program.clone(),
        wait,
        ..Converting::default()
    })
    .await;
    let (first, second) = tokio::join!(
        convert(&app, "rules.docx", SMALL),
        convert(&app, "more.docx", SMALL)
    );
    [first, second]
}

#[test]
fn a_second_conversion_waits_its_turn() {
    run(async {
        let answers = two_at_once("waits", Duration::from_secs(30)).await;
        assert_eq!(answers.map(|answer| answer.status), [200, 200]);
    });
}

#[test]
fn a_second_conversion_that_waits_too_long_is_told_that_the_converter_is_busy() {
    run(async {
        let answers = two_at_once("busy", Duration::from_millis(100)).await;
        let mut outcomes = answers.map(|answer| {
            let (status, reason) = refused(&answer);
            (status, reason.to_string())
        });
        // Which of the two came first is not said
        outcomes.sort();
        assert_eq!(
            outcomes,
            [(200, String::new()), (429, "converter_busy".to_string())]
        );
    });
}

#[test]
fn a_request_that_is_dropped_takes_its_conversion_with_it() {
    run(async {
        let stand_in = StandIn::new("stalls-once.sh", "dropped");
        let app = app_converting(Converting {
            pandoc: stand_in.program.clone(),
            wait: Duration::from_secs(1),
            ..Converting::default()
        })
        .await;
        let first =
            tokio::time::timeout(Duration::from_secs(2), convert(&app, "rules.docx", SMALL));
        assert!(first.await.is_err(), "the first conversion never ends");
        // The turn is free at once
        assert_eq!(convert(&app, "rules.docx", SMALL).await.status, 200);
        let pid = std::fs::read_to_string(stand_in.folder.join("pid")).unwrap();
        assert!(!Path::new("/proc").join(pid.trim()).exists());
    });
}

#[test]
fn a_server_without_pandoc_refuses_word_and_odt_files_for_the_missing_converter() {
    run(async {
        let app = app_converting(Converting {
            pandoc: PathBuf::from("/nonexistent/pandoc"),
            ..Converting::default()
        })
        .await;
        let odt: &[u8] = include_bytes!("fixtures/example-club-rules.odt");
        for (name, bytes) in [("rules.docx", SMALL), ("rules.odt", odt)] {
            let answer = convert(&app, name, bytes).await;
            assert_eq!(refused(&answer), (415, "converter_missing"), "{name}");
        }
    });
}

#[test]
fn a_server_without_pandoc_still_converts_markdown_and_text_files() {
    run(async {
        let app = app_converting(Converting {
            pandoc: PathBuf::from("/nonexistent/pandoc"),
            ..Converting::default()
        })
        .await;
        let statuses = [
            convert(&app, "rules.md", "# Rules\n").await.status,
            convert(&app, "rules.txt", "Rules\n").await.status,
        ];
        assert_eq!(statuses, [200, 200]);
    });
}

#[test]
fn no_file_is_left_behind_by_a_conversion_also_a_failed_one() {
    run(async {
        let stand_in = StandIn::new("watched.sh", "watched");
        let app = app_converting(Converting {
            pandoc: stand_in.program.clone(),
            ..Converting::default()
        })
        .await;
        let odt: &[u8] = include_bytes!("fixtures/example-club-rules.odt");
        let statuses = [
            convert(&app, "rules.docx", SMALL).await.status,
            convert(&app, "rules.odt", odt).await.status,
            convert(&app, "broken.docx", &SMALL[..100]).await.status,
            // Reaches pandoc, which fails on it
            convert(&app, "odt.docx", odt).await.status,
        ];
        assert_eq!(statuses, [200, 200, 400, 400]);
        let left: Vec<_> = std::fs::read_dir(stand_in.folder.join("work"))
            .unwrap()
            .map(|file| file.unwrap().file_name())
            .collect();
        assert!(left.is_empty(), "{left:?}");
    });
}

#[test]
fn nothing_of_a_converted_file_is_logged() {
    // On one thread, so that the lines are caught
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let logged = runtime.block_on(async {
        let app = TestApp::new(tile_context::module()).await;
        let logs = record_logs();
        assert_eq!(convert(&app, "rules.docx", SMALL).await.status, 200);
        let odt: &[u8] = include_bytes!("fixtures/example-club-rules.odt");
        assert_eq!(convert(&app, "odt.docx", odt).await.status, 400);
        logs.text()
    });
    for word in ["Juniors", "half year", "Example Club"] {
        assert!(!logged.contains(word), "{word} is logged");
    }
}

#[test]
fn a_contact_link_in_a_footnote_leaves_its_text() {
    run(async {
        let app = TestApp::new(tile_context::module()).await;
        let file = "The fee is due.[^1]\n\n[^1]: [Office](mailto:office@club.example)\n";
        let answer = convert(&app, "rules.md", file).await;
        assert_eq!(
            answer.body["markdown"],
            "The fee is due.[^1]\n\n[^1]: Office\n"
        );
    });
}

/// A Word file's two lists in a row, between which pandoc writes a space of
/// its own.
#[test]
fn two_lists_that_follow_each_other_have_nothing_between_them() {
    run(async {
        let app = TestApp::new(tile_context::module()).await;
        let answer = convert(&app, "rules.docx", SMALL).await;
        let markdown = answer.body["markdown"].as_str().unwrap();
        assert!(!markdown.contains("&nbsp;"), "{markdown}");
    });
}

/// The title and the lines of text of a converted file.
async fn lines(name: &str, bytes: &[u8]) -> (String, Vec<String>) {
    let app = TestApp::new(tile_context::module()).await;
    let answer = convert(&app, name, bytes).await;
    assert_eq!(answer.status, 200, "{}", answer.body);
    let lines = answer.body["markdown"].as_str().unwrap();
    assert!(!lines.contains('\u{c}'), "a page break is left");
    (
        answer.body["title"].as_str().unwrap().to_string(),
        lines
            .lines()
            .map(|line| line.trim().to_string())
            .filter(|line| !line.is_empty())
            .collect(),
    )
}

const PDF: &[u8] = include_bytes!("fixtures/example-club-rules.pdf");

#[test]
fn a_pdf_gives_the_text_of_its_pages_and_its_own_title() {
    run(async {
        let (title, lines) = lines("rules.PDF", PDF).await;
        assert_eq!(
            (title.as_str(), lines),
            (
                "Example Club rules",
                [
                    "Example Club rules",
                    "The fee is due in March.",
                    "\\# 4 is the room for members.",
                    "Juniors pay half of the fee.",
                ]
                .map(String::from)
                .to_vec()
            )
        );
    });
}

#[test]
fn a_pdf_without_a_title_of_its_own_gets_the_files_name() {
    run(async {
        let file = include_bytes!("fixtures/example-club-long.pdf");
        let (title, _) = lines("hall-duty.pdf", file).await;
        assert_eq!(title, "hall-duty");
    });
}

/// The text of a PDF is plain text: none of it is read as Markdown.
#[test]
fn what_looks_like_markdown_in_a_pdf_stays_the_text_it_is() {
    run(async {
        let app = TestApp::new(tile_context::module()).await;
        let file = include_bytes!("fixtures/example-club-marks.pdf");
        let answer = convert(&app, "marks.pdf", file).await;
        let markdown = answer.body["markdown"].as_str().unwrap();
        let mut said = String::new();
        for event in Parser::new_ext(markdown, marks()) {
            match event {
                Event::Start(Tag::Paragraph) | Event::End(TagEnd::Paragraph) => said.push('\n'),
                Event::Text(words) => said.push_str(&words),
                Event::SoftBreak => said.push('\n'),
                other => panic!("{other:?} of {markdown}"),
            }
        }
        // Where pdftotext puts its spaces is its own affair
        let squeezed = |line: &str| line.replace(' ', "");
        let said: Vec<String> = said
            .lines()
            .map(squeezed)
            .filter(|line| !line.is_empty())
            .collect();
        assert_eq!(
            said,
            [
                "# 4 is the room",
                "## Not a heading",
                "> not a quote",
                "- 5 degrees",
                "+ extra",
                "* a star",
                "1986. A good year",
                "===",
                "--- end",
                "| a | b |",
                "|---|---|",
                "Keys *are* kept _here_ and __there__.",
                "See [the board](later) <b>now</b> &amp; `then` ~~so~~ \\ back",
                "Write to club_office@club.example",
                "```",
                "[1]: note",
            ]
            .map(squeezed)
        );
    });
}

/// Every mark of Markdown that the reader of the library could know.
fn marks() -> Options {
    Options::ENABLE_TABLES
        | Options::ENABLE_FOOTNOTES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_YAML_STYLE_METADATA_BLOCKS
}

#[test]
fn a_pdf_without_text_is_refused_as_scanned() {
    run(async {
        let app = TestApp::new(tile_context::module()).await;
        let scan: &[u8] = include_bytes!("fixtures/example-club-scan.pdf");
        let answer = convert(&app, "scan.pdf", scan).await;
        assert_eq!(refused(&answer), (400, "file_scanned"));
    });
}

#[test]
fn a_pdf_that_is_broken_or_locked_is_refused_as_unreadable() {
    run(async {
        let app = TestApp::new(tile_context::module()).await;
        let locked: &[u8] = include_bytes!("fixtures/example-club-locked.pdf");
        let files = [
            ("cut.pdf", &PDF[..PDF.len() / 2]),
            ("text.pdf", b"Rules".as_slice()),
            ("word.pdf", SMALL),
            ("empty.pdf", b"".as_slice()),
            ("locked.pdf", locked),
        ];
        for (name, bytes) in files {
            let answer = convert(&app, name, bytes).await;
            assert_eq!(refused(&answer), (400, "file_unreadable"), "{name}");
        }
    });
}

/// Twelve pages of text and no heading among them, as most PDF files are.
#[test]
fn a_long_pdf_without_headings_can_be_added_and_found_by_its_last_line() {
    run(async {
        let app = TestApp::new(tile_context::module()).await;
        let admin = app.admin().await;
        let file = include_bytes!("fixtures/example-club-long.pdf");
        let converted = convert(&app, "duty.pdf", file).await.body;
        assert!(converted["markdown"].as_str().unwrap().len() > 30_000);
        let document = json!({
            "title": converted["title"],
            "section": "Documents",
            "url": "",
            "markdown": converted["markdown"],
            "file_name": "duty.pdf",
        });
        let added = app
            .send(&admin, "POST", "/admin/documents", document)
            .await
            .status;
        let hits = app.get(&admin, "/search?q=sauna").await.body;
        assert_eq!(
            (added, &hits["hits"][0]["title"]),
            (201, &json!("duty")),
            "{hits}"
        );
    });
}

#[test]
fn a_server_without_pdftotext_refuses_pdf_files_only() {
    run(async {
        let app = app_converting(Converting {
            pdftotext: PathBuf::from("/nonexistent/pdftotext"),
            ..Converting::default()
        })
        .await;
        let pdf = convert(&app, "rules.pdf", PDF).await;
        assert_eq!(refused(&pdf), (415, "converter_missing"));
        let others = [
            convert(&app, "rules.docx", SMALL).await.status,
            convert(&app, "rules.md", "# Rules\n").await.status,
            convert(&app, "rules.txt", "Rules\n").await.status,
        ];
        assert_eq!(others, [200, 200, 200]);
    });
}

#[test]
fn a_pdf_that_needs_more_memory_than_allowed_is_stopped() {
    run(async {
        let stand_in = StandIn::new("greedy.sh", "greedy");
        let app = app_converting(Converting {
            pdftotext: stand_in.program.clone(),
            memory_mb: 96,
            ..Converting::default()
        })
        .await;
        let answer = convert(&app, "rules.pdf", PDF).await;
        assert_eq!(refused(&answer), (400, "conversion_out_of_memory"));
    });
}

/// Four pages with a footer that counts them, a header from the second on,
/// a table that goes on with its heading repeated, and a sentence that runs
/// over the first page break.
#[test]
fn a_pdf_leaves_out_what_repeats_at_the_top_and_bottom_of_its_pages() {
    run(async {
        let file = include_bytes!("fixtures/example-club-handbook.pdf");
        let (_, outline) = read("handbook.pdf", file).await;
        assert_eq!(
            outline,
            [
                // A header is said once, before the text
                "p Example Club members' handbook",
                "p Rules of the hall Every member helps to keep the hall tidy. Fees Member Fee \
                 Junior 100 The last one to leave locks the door and hands the key to the \
                 caretaker. 12 players make a full squad.",
                "p Member Fee Senior 200",
                "p Member Fee Support 50 The board meets once a month.",
            ]
        );
    });
}
