//! Uploaded documents: converted, added, and kept apart from the crawler.

#[path = "support/library.rs"]
mod library;

use std::io::Write;
use std::sync::{Arc, Mutex};

use library::{library_of, site::Site, ADMIN};
use skali_module_api::serde_json::Value;
use skali_testing::{json, run, Answer, TestApp};

/// Uploads a file to be converted, as an admin.
async fn convert(app: &TestApp, name: &str, bytes: impl Into<Vec<u8>>) -> Answer {
    let admin = app.admin().await;
    let path = format!("/admin/documents/convert?name={name}");
    app.post_file(&admin, &path, bytes.into()).await
}

async fn stored(app: &TestApp) -> i64 {
    skali_module_api::sqlx::query_scalar("SELECT count(*) FROM context.page")
        .fetch_one(app.db())
        .await
        .unwrap()
}

#[test]
fn a_markdown_file_gives_its_title_and_its_text_by_the_rules() {
    run(async {
        let app = TestApp::new(tile_context::module()).await;
        let file = "# Example Club *rules*\n\
                    \n\
                    Fees\n\
                    ----\n\
                    \n\
                    Mail [the **office**](mailto:office@club.example), ring [us](TEL:+4600), \
                    write <board@club.example> or see [the site](https://club.example).\n\
                    \n\
                    ![logo](logo.png)\n\
                    \n\
                    <div>hidden</div>\n\
                    \n\
                    All <b>members</b>.\n\
                    \n\
                    ### Ask [Kim][kim]\n\
                    \n\
                    [kim]: mailto:kim@club.example\n";
        let answer = convert(&app, "rules.md", file).await;
        assert_eq!(
            answer.body,
            json!({
                "title": "Example Club rules",
                "markdown": "## Example Club *rules*\n\
                             \n\
                             ### Fees\n\
                             \n\
                             Mail the **office**, ring us, write board@club.example or see \
                             [the site](https://club.example).\n\
                             \n\n\n\n\
                             All members.\n\
                             \n\
                             #### Ask Kim\n\
                             \n\n",
            })
        );
    });
}

#[test]
fn a_text_file_is_left_untouched_and_named_after_its_file() {
    run(async {
        let app = TestApp::new(tile_context::module()).await;
        let file = "# Not a heading\n<b>[us](tel:1)</b>\n";
        let answer = convert(&app, "Opening%20hours.TXT", file).await;
        assert_eq!(
            answer.body,
            json!({ "title": "Opening hours", "markdown": file })
        );
    });
}

#[test]
fn a_markdown_file_without_a_title_is_named_after_its_file() {
    run(async {
        let app = TestApp::new(tile_context::module()).await;
        let answer = convert(&app, "kit.md", "## Shirts\n").await;
        assert_eq!(answer.body["title"], json!("kit"));
    });
}

#[test]
fn converting_stores_nothing() {
    run(async {
        let app = TestApp::new(tile_context::module()).await;
        let answer = convert(&app, "rules.md", "# Rules\n").await;
        assert_eq!((answer.status, stored(&app).await), (200, 0));
    });
}

/// Adds a document as the admin, and gives the answer.
async fn add(app: &TestApp, document: Value) -> Answer {
    let admin = app.admin().await;
    app.send(&admin, "POST", "/admin/documents", document).await
}

/// A document as the preview sends it.
fn fees() -> Value {
    json!({
        "title": "Membership rules",
        "section": "Documents",
        "url": "",
        "markdown": "## Fees\n\nThe fee is due in bananas.",
        "file_name": "rules.md",
    })
}

/// The result of a call of an MCP tool.
async fn call(app: &TestApp, tool: &str, arguments: Value) -> String {
    let params = json!({ "name": tool, "arguments": arguments });
    let answer = app.mcp("tools/call", params).await;
    answer.body["result"]["content"][0]["text"]
        .as_str()
        .unwrap_or_else(|| panic!("no result: {}", answer.body))
        .to_string()
}

/// A library with the one document, open to the public over MCP.
async fn with_fees() -> (TestApp, i64) {
    let app = TestApp::new(tile_context::module()).await;
    let added = add(&app, fees()).await;
    assert_eq!(added.status, 201, "{}", added.body);
    app.mcp_settings(true, true).await;
    app.grant_to_public("context").await;
    (app, added.body["id"].as_i64().unwrap())
}

fn parsed(text: &str) -> Value {
    skali_module_api::serde_json::from_str(text).unwrap()
}

#[test]
fn an_added_document_is_found_by_search_context() {
    run(async {
        let (app, id) = with_fees().await;
        let found = call(&app, "search_context", json!({ "query": "bananas" })).await;
        let hit = parsed(&found)[0].clone();
        assert_eq!(
            (&hit["id"], &hit["title"], &hit["url"]),
            (&json!(id), &json!("Membership rules"), &json!(""))
        );
    });
}

#[test]
fn an_added_document_is_found_by_the_search_command() {
    run(async {
        let (app, _) = with_fees().await;
        let found = app.command(ADMIN, &["search", "bananas"]).await.unwrap();
        assert!(found.contains("Membership rules"), "{found}");
    });
}

#[test]
fn an_added_document_is_listed_by_list_documents() {
    run(async {
        let (app, id) = with_fees().await;
        let listed = parsed(&call(&app, "list_documents", json!({})).await);
        let document = &listed[0];
        assert_eq!(
            (
                &document["id"],
                &document["title"],
                &document["section"],
                &document["url"]
            ),
            (
                &json!(id),
                &json!("Membership rules"),
                &json!("Documents"),
                &json!("")
            )
        );
    });
}

#[test]
fn an_added_document_is_read_by_get_document() {
    run(async {
        let (app, id) = with_fees().await;
        let text = call(&app, "get_document", json!({ "id": id })).await;
        assert!(
            text.starts_with("# Membership rules\n")
                && text.ends_with("\n\n## Fees\n\nThe fee is due in bananas."),
            "{text}"
        );
    });
}

#[test]
fn the_documents_are_listed_by_section_without_their_text() {
    run(async {
        let app = TestApp::new(tile_context::module()).await;
        for (title, section) in [("Kit", "Guides"), ("Fees", "Documents")] {
            let mut document = fees();
            document["title"] = json!(title);
            document["section"] = json!(section);
            add(&app, document).await;
        }
        let admin = app.admin().await;
        let mut listed = app.get(&admin, "/admin/documents").await.body;
        for document in listed["documents"].as_array_mut().unwrap() {
            let document = document.as_object_mut().unwrap();
            assert!(document.remove("id").unwrap().is_i64());
            assert!(document.remove("changed").unwrap().is_string());
        }
        assert_eq!(
            listed,
            json!({ "documents": [
                { "title": "Fees", "section": "Documents", "file_name": "rules.md" },
                { "title": "Kit", "section": "Guides", "file_name": "rules.md" },
            ] })
        );
    });
}

/// The largest text the library takes, in bytes.
const MOST_TEXT: usize = 1024 * 1024;

fn refused(answer: &Answer) -> (u16, &str) {
    (answer.status, answer.body["reason"].as_str().unwrap_or(""))
}

#[test]
fn a_file_of_another_type_is_refused() {
    run(async {
        let app = TestApp::new(tile_context::module()).await;
        let answer = convert(&app, "rules.exe", "Rules").await;
        assert_eq!(refused(&answer), (400, "file_type_unknown"));
    });
}

#[test]
fn a_file_over_20_mb_is_refused() {
    run(async {
        let app = TestApp::new(tile_context::module()).await;
        let answer = convert(&app, "rules.txt", vec![b'a'; 20 * 1024 * 1024 + 1]).await;
        assert_eq!(refused(&answer), (413, "file_too_large"));
    });
}

#[test]
fn a_file_that_is_not_utf8_is_refused() {
    run(async {
        let app = TestApp::new(tile_context::module()).await;
        // "Lön" in Latin-1
        let answer = convert(&app, "pay.txt", *b"L\xf6n").await;
        assert_eq!(refused(&answer), (400, "file_not_utf8"));
    });
}

#[test]
fn a_file_with_a_nul_byte_is_refused_as_unreadable() {
    run(async {
        let app = TestApp::new(tile_context::module()).await;
        let answer = convert(&app, "rules.txt", *b"a\0b").await;
        assert_eq!(refused(&answer), (400, "file_unreadable"));
    });
}

#[test]
fn a_file_of_more_than_1_mb_of_text_is_refused() {
    run(async {
        let app = TestApp::new(tile_context::module()).await;
        let answer = convert(&app, "rules.md", "a".repeat(MOST_TEXT + 1)).await;
        assert_eq!(refused(&answer), (413, "text_too_large"));
    });
}

/// A text of `bytes` bytes that JSON writes as twice as many.
fn escaped(bytes: usize) -> String {
    "\"\n".repeat(bytes / 2)
}

#[test]
fn a_text_just_under_1_mb_that_json_makes_twice_as_long_is_added() {
    run(async {
        let app = TestApp::new(tile_context::module()).await;
        let mut document = fees();
        document["markdown"] = json!(escaped(MOST_TEXT));
        assert_eq!(add(&app, document).await.status, 201);
    });
}

#[test]
fn an_added_text_over_1_mb_is_refused_as_at_convert() {
    run(async {
        let app = TestApp::new(tile_context::module()).await;
        let mut document = fees();
        document["markdown"] = json!(escaped(MOST_TEXT + 2));
        let answer = add(&app, document.clone()).await;
        // Also when the body is larger than the route reads
        document["markdown"] = json!(escaped(8 * MOST_TEXT));
        let huge = add(&app, document).await;
        assert_eq!(
            (refused(&answer), refused(&huge)),
            ((413, "text_too_large"), (413, "text_too_large"))
        );
    });
}

/// Adds the fees with one field written otherwise, to an empty library.
async fn add_with(field: &str, value: &str) -> (Answer, i64) {
    let app = TestApp::new(tile_context::module()).await;
    let mut document = fees();
    document[field] = json!(value);
    let answer = add(&app, document).await;
    (answer, stored(&app).await)
}

#[test]
fn a_document_without_a_title_is_refused() {
    run(async {
        let (answer, stored) = add_with("title", "  ").await;
        assert_eq!((refused(&answer), stored), ((400, "title_missing"), 0));
    });
}

#[test]
fn a_document_without_a_section_is_refused() {
    run(async {
        let (answer, stored) = add_with("section", "").await;
        assert_eq!((refused(&answer), stored), ((400, "section_missing"), 0));
    });
}

#[test]
fn an_address_that_is_not_http_or_https_is_refused() {
    run(async {
        for address in [
            "ftp://club.example/rules",
            "javascript:alert(1)",
            "club.example",
        ] {
            let (answer, stored) = add_with("url", address).await;
            assert_eq!((refused(&answer), stored), ((400, "url_invalid"), 0));
        }
    });
}

#[test]
fn title_section_and_address_are_stored_without_the_space_around_them() {
    run(async {
        let app = TestApp::new(tile_context::module()).await;
        let mut document = fees();
        document["title"] = json!(" Rules ");
        document["section"] = json!(" Guides ");
        document["url"] = json!(" https://club.example/rules ");
        add(&app, document).await;
        app.mcp_settings(true, true).await;
        app.grant_to_public("context").await;
        let listed = parsed(&call(&app, "list_documents", json!({})).await);
        assert_eq!(
            (
                &listed[0]["title"],
                &listed[0]["section"],
                &listed[0]["url"]
            ),
            (
                &json!("Rules"),
                &json!("Guides"),
                &json!("https://club.example/rules")
            )
        );
    });
}

/// A library with one crawled page and the uploaded fees, and the document
/// as it is read before anything happens to it.
async fn with_a_crawled_page() -> (Site, TestApp, i64, Value) {
    let (site, app) = library_of(&[("News", "<p>Kit</p>")]).await;
    let id = add(&app, fees()).await.body["id"].as_i64().unwrap();
    let before = read(&app, &format!("/admin/pages/{id}")).await;
    (site, app, id, before)
}

async fn read(app: &TestApp, path: &str) -> Value {
    let admin = app.admin().await;
    app.get(&admin, path).await.body
}

#[test]
fn a_crawl_with_the_default_excludes_leaves_a_document_as_it_was() {
    run(async {
        let (_site, app, id, before) = with_a_crawled_page().await;
        app.command(ADMIN, &["crawl", "--all"]).await.unwrap();
        assert_eq!(read(&app, &format!("/admin/pages/{id}")).await, before);
    });
}

#[test]
fn a_crawl_where_robots_txt_disallows_everything_leaves_a_document_as_it_was() {
    run(async {
        let (site, app, id, before) = with_a_crawled_page().await;
        site.serve("/robots.txt", 200, "User-agent: *\nDisallow: /\n");
        app.command(ADMIN, &["crawl", "--all"]).await.unwrap();
        assert_eq!(read(&app, &format!("/admin/pages/{id}")).await, before);
    });
}

#[test]
fn deleting_the_source_leaves_a_document_as_it_was() {
    run(async {
        let (_site, app, id, before) = with_a_crawled_page().await;
        let admin = app.admin().await;
        let deleted = app.send(&admin, "DELETE", "/admin/source", json!({})).await;
        assert_eq!(deleted.status, 204);
        assert_eq!(read(&app, &format!("/admin/pages/{id}")).await, before);
    });
}

#[test]
fn the_status_the_page_count_and_the_pages_tab_leave_documents_out() {
    run(async {
        let (_site, app) = library_of(&[("News", "<p>Kit</p>")]).await;
        // Also with no exclude that the document's key would match
        let admin = app.admin().await;
        let mut source = read(&app, "/admin/source").await["source"].clone();
        source["excludes"] = json!([]);
        source["sections"][0]["patterns"] = json!(["*"]);
        app.send(&admin, "PUT", "/admin/source", source).await;
        add(&app, fees()).await;
        let status = app.command(ADMIN, &["status", "--json"]).await.unwrap();
        let counted: i64 = parsed(&status)["sections"]
            .as_array()
            .unwrap()
            .iter()
            .map(|section| section["pages"].as_i64().unwrap())
            .sum();
        let listed = read(&app, "/admin/pages").await["pages"].clone();
        assert_eq!(
            (
                counted,
                read(&app, "/admin/source").await["page_count"].clone(),
                listed.as_array().unwrap().len()
            ),
            (1, json!(1), 1)
        );
    });
}

#[test]
fn a_document_is_never_stale_whatever_its_age_and_section() {
    run(async {
        let (_site, app) = library_of(&[("News", "<p>Kit</p>")]).await;
        let id = add(&app, fees()).await.body["id"].as_i64().unwrap();
        // In a section of the crawler, which is fetched every 7 days: not to
        // be had through the routes, which keep the names apart
        skali_module_api::sqlx::query(
            "UPDATE context.page SET fetched = fetched - interval '1 year',
                 section = 'Fixed pages'
             WHERE origin = 'upload'",
        )
        .execute(app.db())
        .await
        .unwrap();
        let admin = app.admin().await;
        let hits = app.get(&admin, "/search?q=bananas").await.body;
        let page = read(&app, &format!("/admin/pages/{id}")).await;
        assert_eq!(
            (&hits["hits"][0]["stale"], &page["status"]),
            (&json!(false), &json!("current"))
        );
    });
}

/// Words that are all different, `separator` between them, in just under 1 MB,
/// and `pineapple` last. Different words make the largest search index.
fn long_text(separator: &str) -> String {
    let mut text = String::new();
    for n in 0.. {
        if text.len() > MOST_TEXT - 100 {
            break;
        }
        text.push_str(&format!("w{n}{separator}"));
    }
    text + "pineapple"
}

/// Adds the text and searches for its last word.
async fn add_and_find(markdown: String) -> (u16, Value) {
    let app = TestApp::new(tile_context::module()).await;
    let mut document = fees();
    document["markdown"] = json!(markdown);
    let added = add(&app, document).await.status;
    let admin = app.admin().await;
    let hits = app.get(&admin, "/search?q=pineapple").await.body;
    (added, hits["hits"][0]["title"].clone())
}

#[test]
fn a_long_text_of_paragraphs_without_headings_is_stored_and_found() {
    run(async {
        let found = add_and_find(long_text("\n\n")).await;
        assert_eq!(found, (201, json!("Membership rules")));
    });
}

#[test]
fn a_long_text_of_lines_is_stored_and_found() {
    run(async {
        let found = add_and_find(long_text("\n")).await;
        assert_eq!(found, (201, json!("Membership rules")));
    });
}

#[test]
fn a_long_text_that_is_a_single_line_is_stored_and_found() {
    run(async {
        let found = add_and_find(long_text(" ")).await;
        assert_eq!(found, (201, json!("Membership rules")));
    });
}

#[test]
fn a_long_single_line_that_looks_like_a_heading_is_stored_and_found() {
    run(async {
        let found = add_and_find(format!("## {}", long_text(" "))).await;
        assert_eq!(found, (201, json!("Membership rules")));
    });
}

#[test]
fn a_long_text_without_a_space_is_stored() {
    run(async {
        let app = TestApp::new(tile_context::module()).await;
        let mut document = fees();
        document["markdown"] = json!("é".repeat(MOST_TEXT / 2));
        assert_eq!(add(&app, document).await.status, 201);
    });
}

#[test]
fn an_add_is_audited_with_the_id_and_title_and_without_the_text() {
    run(async {
        let app = TestApp::new(tile_context::module()).await;
        let id = add(&app, fees()).await.body["id"].clone();
        let entries: Vec<String> =
            skali_module_api::sqlx::query_scalar("SELECT to_jsonb(a)::text FROM skali.audit_log a")
                .fetch_all(app.db())
                .await
                .unwrap();
        let entry = parsed(&entries[0]);
        assert_eq!(
            (
                entries.len(),
                &entry["action"],
                &entry["details"],
                entries[0].contains("bananas")
            ),
            (
                1,
                &json!("context.document.added"),
                &json!({ "id": id, "title": "Membership rules" }),
                false
            )
        );
    });
}

#[derive(Clone, Default)]
struct Logged(Arc<Mutex<Vec<u8>>>);

impl Write for Logged {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[test]
fn nothing_of_the_text_is_logged() {
    let logged = Logged::default();
    let writer = logged.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_max_level(tracing::Level::TRACE)
        .with_writer(move || writer.clone())
        .finish();
    // On one thread, so that the lines are caught
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    runtime.block_on(async {
        let app = TestApp::new(tile_context::module()).await;
        let _default = tracing::subscriber::set_default(subscriber);
        convert(&app, "rules.md", "The fee is due in bananas.").await;
        add(&app, fees()).await;
        // Also of one that is refused
        let mut refused = fees();
        refused["title"] = json!("");
        add(&app, refused).await;
    });
    let logged = String::from_utf8(logged.0.lock().unwrap().clone()).unwrap();
    assert!(!logged.contains("bananas"), "{logged}");
}

#[test]
fn a_contact_link_in_an_underlined_heading_leaves_a_heading_of_its_text() {
    run(async {
        let app = TestApp::new(tile_context::module()).await;
        let file = "Ask [us](mailto:office@club.example)\n====\n\nSoon.\n";
        let answer = convert(&app, "ask.md", file).await;
        assert_eq!(
            answer.body,
            json!({ "title": "Ask us", "markdown": "## Ask us\n\nSoon.\n" })
        );
    });
}

/// Saves the fees with one field written otherwise over the document.
async fn edit(app: &TestApp, id: i64, field: &str, value: &str) -> Answer {
    let mut document = fees();
    document[field] = json!(value);
    let admin = app.admin().await;
    let path = format!("/admin/documents/{id}");
    app.send(&admin, "PUT", &path, document).await
}

#[test]
fn a_saved_edit_is_what_the_search_finds_and_get_document_gives() {
    run(async {
        let (app, id) = with_fees().await;
        let saved = edit(&app, id, "markdown", "The fee is due in cherries.").await;
        assert_eq!(saved.status, 200, "{}", saved.body);
        let old = parsed(&call(&app, "search_context", json!({ "query": "bananas" })).await);
        let new = parsed(&call(&app, "search_context", json!({ "query": "cherries" })).await);
        let text = call(&app, "get_document", json!({ "id": id })).await;
        assert!(
            old == json!([])
                && new[0]["id"] == json!(id)
                && text.ends_with("\n\nThe fee is due in cherries."),
            "{old} {new} {text}"
        );
    });
}

/// When the document's text last changed, as the list has it.
async fn changed(app: &TestApp) -> Value {
    read(app, "/admin/documents").await["documents"][0]["changed"].clone()
}

#[test]
fn an_edit_moves_changed_only_when_the_text_differs() {
    run(async {
        let (app, id) = with_fees().await;
        let added = changed(&app).await;
        edit(&app, id, "title", "Fees").await;
        let retitled = changed(&app).await;
        edit(&app, id, "markdown", "Cherries.").await;
        assert_eq!(
            (retitled == added, changed(&app).await == added),
            (true, false)
        );
    });
}

#[test]
fn a_document_is_read_with_its_text_and_details_to_be_edited() {
    run(async {
        let (app, id) = with_fees().await;
        let document = read(&app, &format!("/admin/documents/{id}")).await;
        assert_eq!(document, fees());
    });
}

#[test]
fn an_edit_is_checked_as_an_add_is() {
    run(async {
        let (app, id) = with_fees().await;
        for (field, value, reason) in [
            ("title", "  ", "title_missing"),
            ("section", "", "section_missing"),
            ("url", "club.example", "url_invalid"),
        ] {
            let answer = edit(&app, id, field, value).await;
            assert_eq!(refused(&answer), (400, reason));
        }
        let kept = read(&app, &format!("/admin/documents/{id}")).await;
        assert_eq!(kept, fees());
    });
}

#[test]
fn an_edited_text_just_under_1_mb_is_saved_and_one_over_it_is_refused() {
    run(async {
        let (app, id) = with_fees().await;
        let under = edit(&app, id, "markdown", &escaped(MOST_TEXT)).await;
        let over = edit(&app, id, "markdown", &escaped(MOST_TEXT + 2)).await;
        // Also when the body is larger than the route reads
        let huge = edit(&app, id, "markdown", &escaped(8 * MOST_TEXT)).await;
        assert_eq!(
            (under.status, refused(&over), refused(&huge)),
            (200, (413, "text_too_large"), (413, "text_too_large"))
        );
    });
}

async fn delete(app: &TestApp, id: i64) -> Answer {
    let admin = app.admin().await;
    let path = format!("/admin/documents/{id}");
    app.send(&admin, "DELETE", &path, json!({})).await
}

#[test]
fn a_deleted_document_is_no_longer_found_listed_or_read() {
    run(async {
        let (app, id) = with_fees().await;
        assert_eq!(delete(&app, id).await.status, 204);
        let found = parsed(&call(&app, "search_context", json!({ "query": "bananas" })).await);
        let listed = parsed(&call(&app, "list_documents", json!({})).await);
        let params = json!({ "name": "get_document", "arguments": { "id": id } });
        let got = app.mcp("tools/call", params).await.body;
        let admins = read(&app, "/admin/documents").await;
        assert!(
            found == json!([])
                && listed == json!([])
                && admins == json!({ "documents": [] })
                && !got.to_string().contains("bananas"),
            "{found} {listed} {admins} {got}"
        );
    });
}

#[test]
fn a_crawled_page_is_not_read_changed_or_deleted_by_the_document_routes() {
    run(async {
        let (_site, app) = library_of(&[("News", "<p>Kit</p>")]).await;
        let id = read(&app, "/admin/pages").await["pages"][0]["id"]
            .as_i64()
            .unwrap();
        let before = read(&app, &format!("/admin/pages/{id}")).await;
        let admin = app.admin().await;
        let got = app.get(&admin, &format!("/admin/documents/{id}")).await;
        let changed = edit(&app, id, "title", "Taken over").await;
        let deleted = delete(&app, id).await;
        assert_eq!(
            (refused(&got), refused(&changed), refused(&deleted)),
            (
                (404, "no_document"),
                (404, "no_document"),
                (404, "no_document")
            )
        );
        assert_eq!(read(&app, &format!("/admin/pages/{id}")).await, before);
    });
}

#[test]
fn a_document_in_a_section_of_the_crawler_is_refused_when_added_and_when_saved() {
    run(async {
        let (_site, app) = library_of(&[("News", "<p>Kit</p>")]).await;
        let mut document = fees();
        document["section"] = json!(" Fixed pages ");
        let added = add(&app, document).await;
        let id = add(&app, fees()).await.body["id"].as_i64().unwrap();
        let saved = edit(&app, id, "section", "Fixed pages").await;
        assert_eq!(
            (refused(&added), refused(&saved)),
            ((400, "section_name_taken"), (400, "section_name_taken"))
        );
        let listed = read(&app, "/admin/documents").await;
        assert_eq!(listed["documents"].as_array().unwrap().len(), 1);
    });
}

/// Saves the source with its section of the fixed pages named `name`.
async fn name_a_section(app: &TestApp, name: &str) -> Answer {
    let mut source = read(app, "/admin/source").await["source"].clone();
    source["sections"][3]["name"] = json!(name);
    let admin = app.admin().await;
    app.send(&admin, "PUT", "/admin/source", source).await
}

#[test]
fn a_source_with_a_section_that_a_document_has_is_refused() {
    run(async {
        let (_site, app) = library_of(&[("News", "<p>Kit</p>")]).await;
        add(&app, fees()).await;
        let before = read(&app, "/admin/source").await;
        let answer = name_a_section(&app, " Documents ").await;
        assert_eq!(refused(&answer), (400, "section_name_of_documents"));
        assert_eq!(read(&app, "/admin/source").await, before);
    });
}

#[test]
fn a_name_the_crawler_no_longer_has_is_free_for_documents() {
    run(async {
        let (_site, app) = library_of(&[("News", "<p>Kit</p>")]).await;
        // The crawled page keeps the old name until it is fetched again
        let old = read(&app, "/admin/pages").await["pages"][0]["section"].clone();
        assert_eq!(old, json!("Fixed pages"));
        assert_eq!(name_a_section(&app, "Renamed").await.status, 200);
        let mut document = fees();
        document["section"] = old;
        assert_eq!(add(&app, document).await.status, 201);
    });
}

#[test]
fn an_edit_and_a_delete_are_audited_with_the_id_and_title_and_without_the_text() {
    run(async {
        let app = TestApp::new(tile_context::module()).await;
        let id = add(&app, fees()).await.body["id"].as_i64().unwrap();
        edit(&app, id, "title", "Fees").await;
        delete(&app, id).await;
        let entries: Vec<String> = skali_module_api::sqlx::query_scalar(
            "SELECT to_jsonb(a)::text FROM skali.audit_log a ORDER BY id",
        )
        .fetch_all(app.db())
        .await
        .unwrap();
        let audited: Vec<(Value, Value)> = entries
            .iter()
            .skip(1)
            .map(|entry| {
                let entry = parsed(entry);
                (entry["action"].clone(), entry["details"].clone())
            })
            .collect();
        let details = json!({ "id": id, "title": "Fees" });
        assert_eq!(
            audited,
            [
                (json!("context.document.updated"), details.clone()),
                (json!("context.document.deleted"), details),
            ]
        );
        assert!(!entries.concat().contains("bananas"), "{entries:?}");
    });
}

/// Saves the text of a new edition of the file over the document.
async fn replace(app: &TestApp, id: i64, file_name: &str, markdown: &str) -> Answer {
    let mut document = fees();
    document["file_name"] = json!(file_name);
    document["markdown"] = json!(markdown);
    let admin = app.admin().await;
    let path = format!("/admin/documents/{id}?replace=true");
    app.send(&admin, "PUT", &path, document).await
}

/// The document's file name, when it was uploaded and when its text changed.
async fn file_and_dates(app: &TestApp, id: i64) -> (Value, Value, Value) {
    let document = read(app, &format!("/admin/documents/{id}")).await;
    let page = read(app, &format!("/pages/{id}")).await;
    (
        document["file_name"].clone(),
        page["fetched"].clone(),
        page["changed"].clone(),
    )
}

#[test]
fn a_replaced_document_keeps_its_id_and_only_its_new_text_is_found() {
    run(async {
        let (app, id) = with_fees().await;
        let saved = replace(&app, id, "rules.md", "The fee is due in cherries.").await;
        assert_eq!((saved.status, &saved.body), (200, &json!({ "id": id })));
        let old = parsed(&call(&app, "search_context", json!({ "query": "bananas" })).await);
        let new = parsed(&call(&app, "search_context", json!({ "query": "cherries" })).await);
        assert_eq!((old, &new[0]["id"]), (json!([]), &json!(id)));
    });
}

#[test]
fn replacing_stores_the_new_file_name_and_when_it_was_uploaded_and_an_edit_neither() {
    run(async {
        let (app, id) = with_fees().await;
        let (_, uploaded, changed) = file_and_dates(&app, id).await;

        edit(&app, id, "file_name", "other.md").await;
        let edited = file_and_dates(&app, id).await;
        assert_eq!(
            edited,
            (json!("rules.md"), uploaded.clone(), changed.clone())
        );

        // The same text: uploaded anew, but not changed
        replace(
            &app,
            id,
            "rules-2.md",
            "## Fees\n\nThe fee is due in bananas.",
        )
        .await;
        let (name, uploaded_again, unchanged) = file_and_dates(&app, id).await;
        assert_eq!((name, &unchanged), (json!("rules-2.md"), &changed));
        assert_ne!(uploaded_again, uploaded);

        replace(&app, id, "rules-3.md", "Cherries.").await;
        assert_ne!(file_and_dates(&app, id).await.2, changed);
    });
}

#[test]
fn a_file_that_cannot_be_converted_leaves_the_document_as_it_was() {
    run(async {
        let (app, id) = with_fees().await;
        let before = file_and_dates(&app, id).await;
        let answer = convert(&app, "rules.md", vec![0xff, 0xfe]).await;
        assert_eq!(refused(&answer), (400, "file_not_utf8"));
        assert_eq!(file_and_dates(&app, id).await, before);
    });
}

#[test]
fn a_replacement_is_audited_with_the_id_and_title_and_without_the_text() {
    run(async {
        let (app, id) = with_fees().await;
        replace(&app, id, "rules.md", "The fee is due in cherries.").await;
        let entry: String = skali_module_api::sqlx::query_scalar(
            "SELECT to_jsonb(a)::text FROM skali.audit_log a ORDER BY id DESC LIMIT 1",
        )
        .fetch_one(app.db())
        .await
        .unwrap();
        let audited = parsed(&entry);
        assert_eq!(
            (&audited["action"], &audited["details"]),
            (
                &json!("context.document.replaced"),
                &json!({ "id": id, "title": "Membership rules" })
            )
        );
        assert!(!entry.contains("cherries"), "{entry}");
    });
}
