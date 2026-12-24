//! The Pages tab's routes: what the admin sees of what was fetched.

#[path = "support/library.rs"]
mod support;

use skali_module_api::serde_json::Value;
use skali_module_api::sqlx;
use skali_testing::{json, run, TestApp};
use support::{crawl, library_from, library_of, ADMIN};

/// The answer of `GET path` to the admin who set the library up.
async fn read(app: &TestApp, path: &str) -> Value {
    let admin = app.user(ADMIN).await;
    app.get(&admin, path).await.body
}

#[test]
fn the_list_has_every_page_of_the_library_with_what_is_known_of_it() {
    run(async {
        let (site, app) =
            library_of(&[("Fees", "<p>Fees</p>"), ("Old rules", "<p>Rules</p>")]).await;
        // A page that is gone is no page of the library
        site.serve("/sida/2", 404, "");
        crawl(&app, "/sida/2").await;
        let mut pages = read(&app, "/admin/pages").await["pages"].clone();
        for page in pages.as_array_mut().unwrap() {
            let page = page.as_object_mut().unwrap();
            assert!(page.remove("id").unwrap().is_i64());
            assert!(page.remove("fetched").unwrap().is_string());
            assert!(page.remove("changed").unwrap().is_string());
        }
        assert_eq!(
            pages,
            json!([{
                "title": "Fees",
                "section": "Fixed pages",
                "url": format!("{}/sida/1", site.address),
                "status": "current",
                "uploaded": false,
            }])
        );
    });
}

#[test]
fn a_page_more_than_twice_its_sections_interval_old_is_stale() {
    run(async {
        // `/sida/*` is fetched every 7 days
        let (_site, app) = library_of(&[("Fees", "<p>Fees</p>")]).await;
        sqlx::query("UPDATE context.page SET fetched = fetched - interval '15 days'")
            .execute(app.db())
            .await
            .unwrap();
        assert_eq!(
            read(&app, "/admin/pages").await["pages"][0]["status"],
            json!("stale")
        );
    });
}

#[test]
fn a_page_is_read_as_markdown_with_its_source_and_dates() {
    run(async {
        let (site, app) = library_of(&[("Fees", "<h1>Juniors</h1><p>Free</p>")]).await;
        let listed = read(&app, "/admin/pages").await["pages"][0].clone();
        let mut page = read(&app, &format!("/admin/pages/{}", listed["id"])).await;
        let markdown = page.as_object_mut().unwrap().remove("markdown");
        assert_eq!(
            (markdown, page["url"].clone(), page),
            (
                Some(json!("## Juniors\n\nFree")),
                json!(format!("{}/sida/1", site.address)),
                listed
            )
        );
    });
}

/// Both of Svenskalag's templates: the text in `contentContainer`, and in a
/// `siteCol` that holds the menu and the login modal too.
#[test]
fn a_page_of_either_template_is_read_from_its_own_text_under_its_own_title() {
    run(async {
        let (_site, app) = library_from(
            &[
                include_str!("fixtures/example-club-fees.html"),
                include_str!("fixtures/example-club-sitecol-fees.html"),
                include_str!("fixtures/example-club-sitecol-rules.html"),
            ]
            .map(str::to_string),
        )
        .await;
        let mut pages = Vec::new();
        for listed in read(&app, "/admin/pages").await["pages"]
            .as_array()
            .unwrap()
        {
            let page = read(&app, &format!("/admin/pages/{}", listed["id"])).await;
            let markdown = page["markdown"].as_str().unwrap();
            pages.push((
                page["title"].as_str().unwrap().to_string(),
                markdown
                    .split(['[', '\n'])
                    .filter(|part| !part.is_empty())
                    .take(2)
                    .collect::<Vec<_>>()
                    .join(" / "),
            ));
        }
        assert_eq!(
            pages,
            [
                ("Avgifter", "## Avgifter / Alla medlemmar betalar en "),
                (
                    "Medlemsavgifter",
                    "## Medlemsavgifter / Avgiften betalas senast i mars."
                ),
                (
                    "Ordningsregler",
                    "## Ordningsregler / Alla ska känna sig välkomna."
                ),
            ]
            .map(|(title, start)| (title.to_string(), start.to_string()))
        );
    });
}
