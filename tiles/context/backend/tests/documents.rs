//! Uploaded documents: converted, added, and kept apart from the crawler.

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
            (&hit["page_id"], &hit["title"], &hit["url"]),
            (&json!(id), &json!("Membership rules"), &json!(""))
        );
    });
}

#[test]
fn an_added_document_is_found_by_the_search_command() {
    run(async {
        let (app, _) = with_fees().await;
        let found = app
            .command("admin@club.example", &["search", "bananas"])
            .await
            .unwrap();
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
