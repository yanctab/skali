//! `skali context search` and the search page's routes, on a library crawled from a
//! local site.

#[path = "support/library.rs"]
mod library;

use library::{crawl, library_of, page, ADMIN};
use skali_module_api::serde_json::{self, Value};
use skali_module_api::sqlx;
use skali_testing::{json, run, Caller, TestApp};

/// The hits of `skali context search ... --json`.
async fn hits(app: &TestApp, args: &[&str]) -> Vec<Value> {
    let line = [&["search"], args, &["--json"]].concat();
    let said = app.command(ADMIN, &line).await.unwrap();
    serde_json::from_str(&said).unwrap()
}

/// The title and heading path of each hit.
async fn found(app: &TestApp, args: &[&str]) -> Vec<Value> {
    hits(app, args)
        .await
        .iter()
        .map(|hit| json!([hit["title"], hit["heading_path"]]))
        .collect()
}

#[test]
fn a_hit_is_a_chunk_under_a_heading_with_the_pages_title_and_its_heading_path() {
    run(async {
        // The extractor puts headings one level down: h1 is `##`
        let (_site, app) = library_of(&[(
            "Members",
            "<p>Welcome</p><h1>Fees</h1><p>Money</p><h2>Juniors</h2><p>Bananas</p>\
             <h1>Kit</h1><p>Shirts</p>",
        )])
        .await;
        assert_eq!(
            [
                found(&app, &["welcome"]).await,
                found(&app, &["bananas"]).await,
                found(&app, &["shirts"]).await,
            ],
            [
                vec![json!(["Members", []])],
                vec![json!(["Members", ["Fees", "Juniors"]])],
                vec![json!(["Members", ["Kit"]])],
            ]
        );
    });
}

#[test]
fn a_pages_chunks_are_rewritten_when_it_changes() {
    run(async {
        let (site, app) = library_of(&[("Members", "<h1>Fees</h1><p>Bananas</p>")]).await;
        site.serve(
            "/sida/1",
            200,
            &page("Members", "<h1>Kit</h1><p>Shirts</p>"),
        );
        crawl(&app, "/sida/1").await;
        assert_eq!(
            (
                found(&app, &["bananas"]).await,
                found(&app, &["shirts"]).await
            ),
            (vec![], vec![json!(["Members", ["Kit"]])])
        );
    });
}

#[test]
fn a_page_that_is_gone_or_redirects_is_not_found() {
    run(async {
        let (site, app) = library_of(&[("One", "<p>Bananas</p>"), ("Two", "<p>Bananas</p>")]).await;
        site.serve("/sida/1", 404, "");
        site.serve("/sida/2", 302, "https://other.example/sida/2");
        crawl(&app, "/sida/1").await;
        crawl(&app, "/sida/2").await;
        assert_eq!(found(&app, &["bananas"]).await, Vec::<Value>::new());
    });
}

#[test]
fn swedish_word_forms_match() {
    run(async {
        let (_site, app) = library_of(&[("Members", "<p>Här står avgifterna för året.</p>")]).await;
        assert_eq!(found(&app, &["avgift"]).await, [json!(["Members", []])]);
    });
}

#[test]
fn a_match_in_a_title_or_heading_outranks_more_matches_in_a_body() {
    run(async {
        let (_site, app) = library_of(&[
            ("Fees", "<p>Money</p>"),
            ("One", "<h1>Fees</h1><p>Money</p>"),
            ("Two", "<p>Fees, fees and fees: all the fees.</p>"),
        ])
        .await;
        // The body is the newest, so only its rank puts it last
        let titles: Vec<Value> = hits(&app, &["fees"])
            .await
            .iter()
            .map(|hit| hit["title"].clone())
            .collect();
        assert_eq!(titles[2], "Two", "{titles:?}");
    });
}

#[test]
fn of_two_equal_matches_the_more_recently_changed_page_comes_first() {
    run(async {
        let (site, app) = library_of(&[("One", "<p>Bananas</p>"), ("Two", "<p>Bananas</p>")]).await;
        let newest_first = found(&app, &["bananas"]).await;
        // Changed in a part that the search does not look for
        site.serve("/sida/1", 200, &page("One", "<p>Bananas!</p>"));
        crawl(&app, "/sida/1").await;
        assert_eq!(
            [newest_first, found(&app, &["bananas"]).await],
            [
                [json!(["Two", []]), json!(["One", []])],
                [json!(["One", []]), json!(["Two", []])],
            ]
        );
    });
}

/// Makes every page of the library look fetched `days` earlier. Time is what
/// a test cannot wait for.
async fn pass_days(app: &TestApp, days: i32) {
    sqlx::query("UPDATE context.page SET fetched = fetched - make_interval(days => $1)")
        .bind(days)
        .execute(app.db())
        .await
        .unwrap();
}

#[test]
fn a_hit_says_which_page_it_is_where_it_is_from_and_shows_the_text_around_the_match() {
    run(async {
        let filler = "lorem ".repeat(100);
        let (site, app) = library_of(&[(
            "Members",
            &format!(
                "<h1>Fees</h1><p>{filler} pay for <a href=\"/sida/9\">bananas</a> {filler}</p>"
            ),
        )])
        .await;
        let hit = hits(&app, &["bananas"]).await.remove(0);
        let extract = hit["extract"].as_str().unwrap();
        assert!(
            extract.contains("pay for bananas lorem") && extract.len() < 300,
            "{extract}"
        );
        assert!(hit["id"].is_i64(), "{hit}");
        assert_eq!(hit["url"], json!(format!("{}/sida/1", site.address)));
        for date in ["fetched", "changed"] {
            let written = hit[date].as_str().unwrap();
            assert!(
                chrono::DateTime::parse_from_rfc3339(written).is_ok(),
                "{written}"
            );
        }
    });
}

#[test]
fn a_hit_is_stale_when_its_page_is_more_than_twice_its_sections_interval_old() {
    run(async {
        // `/sida/*` is fetched every 7 days
        let (_site, app) = library_of(&[("Members", "<p>Bananas</p>")]).await;
        let mut stale = Vec::new();
        for days in [13, 2] {
            pass_days(&app, days).await;
            stale.push(hits(&app, &["bananas"]).await[0]["stale"].clone());
        }
        assert_eq!(stale, [json!(false), json!(true)]);
    });
}

#[test]
fn a_search_gives_8_hits_by_default_and_at_most_20() {
    run(async {
        let headings: String = (1..=22).map(|n| format!("<h1>Bananas {n}</h1>")).collect();
        let (_site, app) = library_of(&[("Members", &headings)]).await;
        assert_eq!(
            [
                hits(&app, &["bananas"]).await.len(),
                hits(&app, &["bananas", "--max", "3"]).await.len(),
                hits(&app, &["bananas", "--max", "50"]).await.len(),
            ],
            [8, 3, 20]
        );
    });
}

#[test]
fn a_search_of_a_section_finds_only_its_pages() {
    run(async {
        let (site, app) = library_of(&[("Members", "<p>Bananas</p>")]).await;
        site.serve("/kontakt", 200, &page("Contact", "<p>Bananas</p>"));
        crawl(&app, "/kontakt").await;
        assert_eq!(
            found(&app, &["bananas", "--section", "Team and start pages"]).await,
            [json!(["Contact", []])]
        );
    });
}

#[test]
fn the_command_prints_each_hit_for_a_reader() {
    run(async {
        let (site, app) = library_of(&[("Members", "<h1>Fees</h1><p>Bananas</p>")]).await;
        pass_days(&app, 15).await;
        let said = app.command(ADMIN, &["search", "bananas"]).await.unwrap();
        let hit = hits(&app, &["bananas"]).await.remove(0);
        let day = |date: &str| hit[date].as_str().unwrap()[..10].to_string();
        assert_eq!(
            said,
            format!(
                "Members > Fees (page {}, stale)\n{}/sida/1\nfetched {}, changed {}\nBananas",
                hit["id"],
                site.address,
                day("fetched"),
                day("changed")
            )
        );
    });
}

#[test]
fn a_search_that_finds_nothing_says_so() {
    run(async {
        let (_site, app) = library_of(&[("Members", "<p>Bananas</p>")]).await;
        let said = app.command(ADMIN, &["search", "shirts"]).await;
        assert_eq!(said, Ok("no hits".to_string()));
    });
}

#[test]
fn a_user_without_context_search_may_not_search() {
    run(async {
        let (_site, app) = library_of(&[]).await;
        app.user("bob@club.example").await;
        let said = app
            .command("bob@club.example", &["search", "bananas"])
            .await;
        assert_eq!(
            said,
            Err(
                "bob@club.example may not run `context search`: it takes context.search"
                    .to_string()
            )
        );
    });
}

/// A member who has been granted the search tile.
async fn searcher(app: &TestApp) -> Caller {
    let bob = app.user("bob@club.example").await;
    app.grant_to_user("context-search", "bob@club.example")
        .await;
    bob
}

#[test]
fn the_search_page_gets_each_matching_page_once_with_stale_ones_marked() {
    run(async {
        let (site, app) = library_of(&[
            (
                "Fees",
                "<h1>Juniors</h1><p>Bananas</p><h1>Kit</h1><p>Bananas</p>",
            ),
            ("Fruit", "<p>Apples and also bananas</p>"),
        ])
        .await;
        sqlx::query(
            "UPDATE context.page SET fetched = fetched - interval '15 days' WHERE path = '/sida/2'",
        )
        .execute(app.db())
        .await
        .unwrap();
        let bob = searcher(&app).await;
        let mut hits = app.get(&bob, "/search?q=bananas").await.body["hits"].clone();
        let found = hits.as_array_mut().unwrap();
        // Which ranks first is the search's own affair
        found.sort_by_key(|hit| hit["title"].to_string());
        for hit in found {
            let hit = hit.as_object_mut().unwrap();
            assert!(hit.remove("id").unwrap().is_i64());
            assert!(hit.remove("fetched").unwrap().is_string());
            assert!(hit.remove("changed").unwrap().is_string());
        }
        assert_eq!(
            hits,
            json!([
                {
                    "title": "Fees",
                    "heading_path": ["Juniors"],
                    "extract": "Bananas",
                    "url": format!("{}/sida/1", site.address),
                    "stale": false,
                    "uploaded": false,
                },
                {
                    "title": "Fruit",
                    "heading_path": [],
                    "extract": "Apples and also bananas",
                    "url": format!("{}/sida/2", site.address),
                    "stale": true,
                    "uploaded": false,
                },
            ])
        );
    });
}

#[test]
fn a_hit_is_opened_as_the_pages_markdown_with_its_source_url() {
    run(async {
        let (site, app) = library_of(&[("Fees", "<h1>Juniors</h1><p>Free</p>")]).await;
        let bob = searcher(&app).await;
        let hit = app.get(&bob, "/search?q=free").await.body["hits"][0].clone();
        let page = app.get(&bob, &format!("/pages/{}", hit["id"])).await;
        assert_eq!(
            (&page.body["markdown"], &page.body["url"]),
            (
                &json!("## Juniors\n\nFree"),
                &json!(format!("{}/sida/1", site.address))
            )
        );
    });
}

#[test]
fn a_member_searches_and_reads_only_once_the_search_tile_is_granted() {
    run(async {
        let (_site, app) = library_of(&[("Fees", "<p>Bananas</p>")]).await;
        let bob = app.user("bob@club.example").await;
        let admin = app.user(ADMIN).await;
        let id = app.get(&admin, "/admin/pages").await.body["pages"][0]["id"].clone();
        let asked = ["/search?q=bananas".to_string(), format!("/pages/{id}")];
        let mut statuses = Vec::new();
        for path in &asked {
            statuses.push(app.get(&bob, path).await.status);
        }
        app.grant_to_user("context-search", "bob@club.example")
            .await;
        for path in &asked {
            statuses.push(app.get(&bob, path).await.status);
        }
        assert_eq!(statuses, [403, 403, 200, 200]);
    });
}

#[test]
fn the_command_prints_an_uploaded_document_as_uploaded_and_with_the_address_it_has() {
    run(async {
        for (url, line) in [
            (
                "https://club.example/rules.pdf",
                "https://club.example/rules.pdf\n",
            ),
            ("", ""),
        ] {
            let app = TestApp::new(tile_context::module()).await;
            let admin = app.admin().await;
            let document = json!({
                "title": "Membership rules",
                "section": "Documents",
                "url": url,
                "markdown": "Bananas",
                "file_name": "rules.md",
            });
            let added = app.send(&admin, "POST", "/admin/documents", document).await;
            assert_eq!(added.status, 201, "{}", added.body);
            let said = app.command(ADMIN, &["search", "bananas"]).await.unwrap();
            let hit = hits(&app, &["bananas"]).await.remove(0);
            let day = |date: &str| hit[date].as_str().unwrap()[..10].to_string();
            assert_eq!(
                said,
                format!(
                    "Membership rules (page {})\n{line}uploaded {}, changed {}\nBananas",
                    hit["id"],
                    day("fetched"),
                    day("changed")
                )
            );
        }
    });
}

#[test]
fn the_search_pages_extract_is_plain_text_and_the_command_lines_is_as_written() {
    run(async {
        let (_site, app) = library_of(&[(
            "Practice",
            "<p>The <a href=\"/sida/2\">juniors</a> practise on bananas</p>\
             <ul><li>Tuesdays</li><li>Fridays</li></ul>\
             <table><tr><th>Group</th><th>Fee</th></tr><tr><td>Youth</td><td>900</td></tr></table>\
             <h4>Good to know</h4><p>Write **early**, snake_case, 2 * 3 and # stay</p>",
        )])
        .await;
        let bob = searcher(&app).await;
        let web = app.get(&bob, "/search?q=bananas").await.body["hits"][0]["extract"].clone();
        let command = hits(&app, &["bananas"]).await[0]["extract"].clone();
        assert_eq!(
            (web, command),
            (
                json!(
                    "juniors practise on bananas Tuesdays Fridays Group Fee Youth 900 \
                     Good to know Write early, snake_case, 2 * 3 and # stay"
                ),
                json!(
                    "juniors practise on bananas - Tuesdays - Fridays | Group | Fee | \
                     | --- | --- | | Youth | 900 | #### Good to know Write **early**, \
                     snake_case, 2 * 3 and # stay"
                ),
            )
        );
    });
}
