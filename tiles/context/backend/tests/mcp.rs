//! The library's MCP tools, through `/mcp`.

#[path = "support/library.rs"]
mod library;

use library::{library_of, ADMIN};
use skali_module_api::serde_json::{self, Value};
use skali_testing::{json, run, TestApp};

/// Turns MCP and anonymous access on and grants the library to the public.
async fn open_to_the_public(app: &TestApp) {
    app.mcp_settings(true, true).await;
    app.grant_to_public("context").await;
}

/// The text a call of `tool` gives.
async fn call(app: &TestApp, tool: &str, arguments: Value) -> String {
    let params = json!({ "name": tool, "arguments": arguments });
    let answer = app.mcp("tools/call", params).await;
    answer.body["result"]["content"][0]["text"]
        .as_str()
        .unwrap_or_else(|| panic!("no result: {}", answer.body))
        .to_string()
}

/// The titles of the hits of a search.
async fn searched(app: &TestApp, arguments: Value) -> Vec<Value> {
    let text = call(app, "search_context", arguments).await;
    let hits: Vec<Value> = serde_json::from_str(&text).unwrap();
    hits.iter().map(|hit| hit["title"].clone()).collect()
}

#[test]
fn search_context_gives_the_hits_with_their_sources_and_dates() {
    run(async {
        let (site, app) = library_of(&[("Members", "<h1>Fees</h1><p>Bananas</p>")]).await;
        open_to_the_public(&app).await;
        let text = call(&app, "search_context", json!({ "query": "bananas" })).await;
        let hit: Value = serde_json::from_str::<Vec<Value>>(&text).unwrap().remove(0);
        let dated = hit["fetched"].is_string() && hit["changed"].is_string();
        assert_eq!(
            (&hit["url"], &hit["heading_path"], &hit["stale"], dated),
            (
                &json!(format!("{}/sida/1", site.address)),
                &json!(["Fees"]),
                &json!(false),
                true
            )
        );
    });
}

#[test]
fn search_context_names_the_page_id_as_list_documents_does_for_get_document() {
    run(async {
        let (_site, app) = library_of(&[("Members", "<p>Bananas</p>")]).await;
        open_to_the_public(&app).await;
        let text = call(&app, "search_context", json!({ "query": "bananas" })).await;
        let hit = serde_json::from_str::<Vec<Value>>(&text).unwrap().remove(0);
        let described = tools(&app).await[0]["description"]
            .as_str()
            .unwrap()
            .contains("its id (which get_document takes)");
        assert_eq!(
            (&hit["id"], hit.get("page_id"), described),
            (&only_id(&app).await, None, true)
        );
    });
}

#[test]
fn search_context_gives_a_page_once_and_counts_its_limit_in_pages() {
    run(async {
        let many: String = (1..=22).map(|n| format!("<h1>Bananas {n}</h1>")).collect();
        let (_site, app) = library_of(&[
            ("Many", &many),
            ("One", "<p>Bananas</p>"),
            ("Two", "<p>Kit</p>"),
        ])
        .await;
        open_to_the_public(&app).await;
        let mut found = [
            searched(&app, json!({ "query": "bananas" })).await,
            searched(&app, json!({ "query": "bananas", "limit": 1 })).await,
        ];
        found[0].sort_by_key(Value::to_string);
        assert_eq!(
            found,
            [vec![json!("Many"), json!("One")], vec![json!("Many")]]
        );
    });
}

#[test]
fn search_context_of_a_section_finds_only_its_pages() {
    run(async {
        let (_site, app) = library_of(&[("Members", "<p>Bananas</p>")]).await;
        open_to_the_public(&app).await;
        let arguments = |section: &str| json!({ "query": "bananas", "section": section });
        assert_eq!(
            [
                searched(&app, arguments("Fixed pages")).await,
                searched(&app, arguments("Team and start pages")).await,
            ],
            [vec![json!("Members")], vec![]]
        );
    });
}

#[test]
fn list_documents_gives_each_page_with_its_source_and_dates_and_no_text() {
    run(async {
        let (site, app) = library_of(&[("Members", "<p>Bananas</p>")]).await;
        site.serve("/sida/9", 404, "");
        app.command(ADMIN, &["crawl", "--page", "/sida/9"])
            .await
            .unwrap();
        open_to_the_public(&app).await;
        let text = call(&app, "list_documents", json!({})).await;
        let mut documents: Vec<Value> = serde_json::from_str(&text).unwrap();
        let document = documents[0].as_object_mut().unwrap();
        for date in ["fetched", "changed"] {
            assert!(document.remove(date).is_some_and(|date| date.is_string()));
        }
        assert!(document.remove("id").is_some_and(|id| id.is_i64()));
        assert_eq!(
            documents,
            [json!({
                "title": "Members",
                "url": format!("{}/sida/1", site.address),
                "section": "Fixed pages",
                "uploaded": false,
            })]
        );
    });
}

#[test]
fn list_documents_of_a_section_gives_only_its_pages() {
    run(async {
        let (_site, app) = library_of(&[("Members", "<p>Bananas</p>")]).await;
        open_to_the_public(&app).await;
        let mut listed = Vec::new();
        for section in ["Fixed pages", "Team and start pages"] {
            let text = call(&app, "list_documents", json!({ "section": section })).await;
            listed.push(serde_json::from_str::<Vec<Value>>(&text).unwrap().len());
        }
        assert_eq!(listed, [1, 0]);
    });
}

/// The id `list_documents` gives the only page of the library.
async fn only_id(app: &TestApp) -> Value {
    let text = call(app, "list_documents", json!({})).await;
    serde_json::from_str::<Vec<Value>>(&text).unwrap()[0]["id"].clone()
}

#[test]
fn get_document_gives_the_pages_markdown_headed_by_its_source_and_dates() {
    run(async {
        let (site, app) = library_of(&[("Members", "<h1>Fees</h1><p>Bananas</p>")]).await;
        open_to_the_public(&app).await;
        let text = call(&app, "list_documents", json!({})).await;
        let listed = serde_json::from_str::<Vec<Value>>(&text).unwrap().remove(0);
        let day = |date: &str| listed[date].as_str().unwrap()[..10].to_string();
        assert_eq!(
            call(&app, "get_document", json!({ "id": listed["id"] })).await,
            format!(
                "# Members\n\nSource: {}/sida/1\nFetched: {}\nChanged: {}\n\n## Fees\n\nBananas",
                site.address,
                day("fetched"),
                day("changed")
            )
        );
    });
}

#[test]
fn a_long_document_comes_in_parts() {
    run(async {
        let long = "<p>Bananas and more bananas.</p>".repeat(2_000);
        let (_site, app) = library_of(&[("Members", &format!("{long}<p>The end.</p>"))]).await;
        open_to_the_public(&app).await;
        let id = only_id(&app).await;
        let params = json!({ "name": "get_document", "arguments": { "id": id } });
        let answer = app.mcp("tools/call", params).await;
        let next = answer.body["result"]["_meta"]["next_part"].clone();
        let first = answer.body["result"]["content"][0]["text"]
            .as_str()
            .unwrap();
        let rest = call(&app, "get_document", json!({ "id": id, "next_part": next })).await;
        assert!(
            !first.contains("The end.") && rest.ends_with("The end."),
            "{next}"
        );
    });
}

#[test]
fn get_document_refuses_an_id_that_is_no_page_of_the_library() {
    run(async {
        let (site, app) = library_of(&[("Members", "<p>Bananas</p>")]).await;
        open_to_the_public(&app).await;
        let id = only_id(&app).await;
        site.serve("/sida/1", 404, "");
        app.command(ADMIN, &["crawl", "--page", "/sida/1"])
            .await
            .unwrap();
        assert_eq!(
            call(&app, "get_document", json!({ "id": id })).await,
            format!("there is no document with id {id}")
        );
    });
}

#[test]
fn get_document_takes_the_id_as_a_string_of_digits() {
    run(async {
        let (_site, app) = library_of(&[("Members", "<p>Bananas</p>")]).await;
        open_to_the_public(&app).await;
        let id = only_id(&app).await;
        assert_eq!(
            call(&app, "get_document", json!({ "id": id.to_string() })).await,
            call(&app, "get_document", json!({ "id": id })).await
        );
    });
}

#[test]
fn get_document_says_what_form_an_id_has_when_given_something_else() {
    run(async {
        let app = TestApp::new(tile_context::module()).await;
        open_to_the_public(&app).await;
        let others = [
            json!({ "id": "Members" }),
            json!({ "id": "24a" }),
            json!({ "id": " 24" }),
            json!({ "id": "+24" }),
            json!({ "id": "-24" }),
            json!({ "id": "" }),
            json!({ "id": "99999999999999999999" }),
            json!({ "id": 2.5 }),
            json!({ "id": true }),
            json!({ "id": null }),
            json!({ "id": [24] }),
            json!({}),
        ];
        for arguments in others {
            assert_eq!(
                call(&app, "get_document", arguments.clone()).await,
                "`id` must be a page's id, a number or a string of digits, such as 24 or \"24\"",
                "{arguments}"
            );
        }
    });
}

/// What `tools/list` gives an anonymous caller.
async fn tools(app: &TestApp) -> Vec<Value> {
    let answer = app.mcp("tools/list", json!({})).await;
    answer.body["result"]["tools"]
        .as_array()
        .unwrap_or_else(|| panic!("no tools: {}", answer.body))
        .clone()
}

#[test]
fn all_three_tools_are_annotated_as_read_only() {
    run(async {
        let app = TestApp::new(tile_context::module()).await;
        open_to_the_public(&app).await;
        let hints: Vec<Value> = tools(&app)
            .await
            .iter()
            .map(|tool| tool["annotations"]["readOnlyHint"].clone())
            .collect();
        assert_eq!(hints, [json!(true), json!(true), json!(true)]);
    });
}

#[test]
fn get_document_lists_its_id_as_a_number_or_a_string_of_digits() {
    run(async {
        let app = TestApp::new(tile_context::module()).await;
        open_to_the_public(&app).await;
        let id = tools(&app).await[2]["inputSchema"]["properties"]["id"].clone();
        assert_eq!(
            (&id["type"], &id["pattern"]),
            (&json!(["integer", "string"]), &json!("^[0-9]+$"))
        );
    });
}

async fn names(app: &TestApp) -> Vec<Value> {
    let listed = tools(app).await;
    listed.iter().map(|tool| tool["name"].clone()).collect()
}

#[test]
fn an_anonymous_caller_lists_the_three_tools_and_searches_a_library_granted_to_the_public() {
    run(async {
        let (_site, app) = library_of(&[("Members", "<p>Bananas</p>")]).await;
        open_to_the_public(&app).await;
        assert_eq!(
            (
                names(&app).await,
                searched(&app, json!({ "query": "bananas" })).await
            ),
            (
                ["search_context", "list_documents", "get_document"]
                    .map(|name| json!(name))
                    .to_vec(),
                vec![json!("Members")]
            )
        );
    });
}

#[test]
fn without_the_library_grant_or_anonymous_access_there_are_no_tools_and_a_call_is_refused() {
    run(async {
        // Anonymous access on or off, and the tile granted to the public
        for (anonymous, granted) in [
            (true, None),
            (true, Some("context-search")),
            (false, Some("context")),
        ] {
            let app = TestApp::new(tile_context::module()).await;
            app.mcp_settings(true, anonymous).await;
            if let Some(tile) = granted {
                app.grant_to_public(tile).await;
            }
            let params = json!({ "name": "search_context", "arguments": { "query": "x" } });
            let called = app.mcp("tools/call", params).await;
            assert_eq!(
                (names(&app).await, &called.body["error"]["message"]),
                (vec![], &json!("there is no tool 'search_context'")),
                "anonymous {anonymous}, granted {granted:?}"
            );
        }
    });
}

/// A library open to the public with one uploaded document, published at
/// `url`, and its id.
async fn uploaded(url: &str) -> (TestApp, Value) {
    let app = TestApp::new(tile_context::module()).await;
    let admin = app.admin().await;
    let document = json!({
        "title": "Membership rules",
        "section": "Documents",
        "url": url,
        "markdown": "## Fees\n\nThe fee is due in bananas.",
        "file_name": "rules.md",
    });
    let added = app.send(&admin, "POST", "/admin/documents", document).await;
    assert_eq!(added.status, 201, "{}", added.body);
    open_to_the_public(&app).await;
    (app, added.body["id"].clone())
}

/// Where the document is published, when it is.
const PUBLISHED: &str = "https://club.example/rules.pdf";

#[test]
fn get_document_heads_an_uploaded_document_with_its_days_and_the_address_it_has() {
    run(async {
        for (url, source) in [
            (PUBLISHED, format!("Source: {PUBLISHED}\n")),
            ("", String::new()),
        ] {
            let (app, id) = uploaded(url).await;
            let text = call(&app, "list_documents", json!({})).await;
            let listed = serde_json::from_str::<Vec<Value>>(&text).unwrap().remove(0);
            let day = |date: &str| listed[date].as_str().unwrap()[..10].to_string();
            assert_eq!(
                call(&app, "get_document", json!({ "id": id })).await,
                format!(
                    "# Membership rules\n\n{source}Uploaded: {}\nChanged: {}\n\n\
                     ## Fees\n\nThe fee is due in bananas.",
                    day("fetched"),
                    day("changed")
                )
            );
        }
    });
}

#[test]
fn search_context_and_list_documents_give_an_uploaded_document_with_the_address_it_has() {
    run(async {
        for url in [PUBLISHED, ""] {
            let (app, _) = uploaded(url).await;
            for (tool, arguments) in [
                ("search_context", json!({ "query": "bananas" })),
                ("list_documents", json!({})),
            ] {
                let text = call(&app, tool, arguments).await;
                let found = serde_json::from_str::<Vec<Value>>(&text).unwrap().remove(0);
                assert_eq!(
                    (&found["title"], &found["url"], &found["uploaded"]),
                    (&json!("Membership rules"), &json!(url), &json!(true)),
                    "{tool}"
                );
            }
        }
    });
}

#[test]
fn the_three_tools_say_what_the_library_holds_and_which_source_to_give() {
    run(async {
        let app = TestApp::new(tile_context::module()).await;
        open_to_the_public(&app).await;
        for tool in tools(&app).await {
            let description = tool["description"].as_str().unwrap();
            for said in [
                "web pages and uploaded documents",
                "the source url, or without one the document's title and the date it was changed",
            ] {
                assert!(
                    description.contains(said),
                    "{}: {description}",
                    tool["name"]
                );
            }
        }
    });
}
