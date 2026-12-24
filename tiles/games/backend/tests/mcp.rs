//! The module's MCP tools, through `/mcp`.

use skali_module_api::serde_json::Value;
use skali_testing::{json, run, TestApp};

/// The name and the read-only hint of every tool an anonymous caller lists.
async fn tools(app: &TestApp) -> Vec<(Value, Value)> {
    let answer = app.mcp("tools/list", json!({})).await;
    let tools = answer.body["result"]["tools"].as_array();
    tools
        .map(Vec::as_slice)
        .unwrap_or_default()
        .iter()
        .map(|tool| {
            (
                tool["name"].clone(),
                tool["annotations"]["readOnlyHint"].clone(),
            )
        })
        .collect()
}

#[test]
fn an_anonymous_caller_lists_the_two_tools_only_while_the_games_are_public() {
    run(async {
        let app = TestApp::new(tile_games::module()).await;
        app.mcp_settings(true, true).await;
        let ungranted = tools(&app).await;
        app.grant_to_public("games").await;
        let granted = tools(&app).await;
        app.mcp_settings(true, false).await;
        let closed = tools(&app).await;
        assert_eq!(
            (ungranted, granted, closed),
            (
                vec![],
                vec![
                    (json!("list_games"), json!(true)),
                    (json!("list_seasons"), json!(true)),
                ],
                vec![]
            )
        );
    });
}
