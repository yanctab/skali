//! Mail a tile sends, read back from the test app's outbox (ADR 0031).

use skali_module_api::axum::Json;
use skali_module_api::{Attachment, Ctx, Mail, Module, Permission, Route, Rule, Tile};
use skali_testing::{json, run, TestApp};

/// What the route answers with: a result per address, or why nothing was sent.
async fn sent(ctx: &Ctx, mail: Mail) -> Json<serde_json::Value> {
    Json(match ctx.mail().send(mail).await {
        Ok(results) => json!({ "results": results
            .into_iter()
            .map(|(address, result)| json!([address, result.is_ok()]))
            .collect::<Vec<_>>() }),
        Err(error) => json!({ "error": error.to_string() }),
    })
}

fn news() -> Mail {
    Mail {
        to: vec![
            "ann@club.example".to_string(),
            "bob@club.example".to_string(),
        ],
        subject: "News".to_string(),
        text: "Hello".to_string(),
        attachments: vec![Attachment {
            name: "news.txt".to_string(),
            content_type: "text/plain".to_string(),
            bytes: b"all of it".to_vec(),
        }],
    }
}

async fn send_news(ctx: Ctx) -> Json<serde_json::Value> {
    sent(&ctx, news()).await
}

fn notes() -> Module {
    Module::new("notes")
        .tile(Tile::new("notes").available_with("notes.read"))
        .permissions([Permission::new("read", Rule::LoggedIn)])
        .routes([Route::get("/news", "read", send_news)])
}

#[test]
fn a_mail_a_route_sends_is_in_the_outbox_with_a_result_per_address() {
    run(async {
        let app = TestApp::new(notes()).await;
        let admin = app.admin().await;
        let answer = app.get(&admin, "/news").await;
        assert_eq!(
            (answer.body, app.outbox()),
            (
                json!({ "results": [["ann@club.example", true], ["bob@club.example", true]] }),
                vec![news()]
            )
        );
    });
}
