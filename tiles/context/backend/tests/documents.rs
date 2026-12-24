//! Uploaded documents: converted, added, and kept apart from the crawler.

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
