//! skali's one timezone, as a tile reads it through its context (ADR 0030).

use std::sync::{Arc, Mutex};

use skali_module_api::axum::Json;
use skali_module_api::clap;
use skali_module_api::{
    sqlx, Command, Ctx, Module, Permission, Route, Rule, Tile, Tool, ToolResult,
};
use skali_testing::{json, run, TestApp};

async fn zone(ctx: Ctx) -> Json<serde_json::Value> {
    Json(json!(ctx.timezone().name()))
}

fn clock() -> Module {
    Module::new("clock")
        .tile(Tile::new("clock").available_with("clock.tell"))
        .permissions([
            Permission::new("read", Rule::LoggedIn),
            Permission::new("tell", Rule::Public),
        ])
        .routes([Route::get("/zone", "read", zone)])
        .commands([Command::new(
            clap::Command::new("zone"),
            "read",
            |ctx: Ctx, _| async move { Ok(ctx.timezone().to_string()) },
        )])
        .tools([Tool::new(
            "zone",
            "Gives the zone",
            json!({ "type": "object" }),
            "tell",
            zone_tool,
        )])
}

async fn zone_tool(ctx: Ctx, _args: serde_json::Value) -> ToolResult {
    Ok(json!(ctx.timezone().name()))
}

/// Leaves skali no timezone to read: it stands for a database that fails.
async fn unreadable_timezone(app: &TestApp) {
    let ctx = app.system_context().await;
    sqlx::query("DELETE FROM skali.general_settings")
        .execute(ctx.db())
        .await
        .unwrap();
}

#[test]
fn a_route_gets_stockholm_until_a_zone_is_set_and_then_that_zone() {
    run(async {
        let app = TestApp::new(clock()).await;
        let admin = app.admin().await;
        let before = app.get(&admin, "/zone").await.body;
        app.set_timezone("Pacific/Auckland").await;
        let after = app.get(&admin, "/zone").await.body;
        assert_eq!(
            (before, after),
            (json!("Europe/Stockholm"), json!("Pacific/Auckland"))
        );
    });
}

#[test]
fn the_tick_gets_the_set_zone() {
    run(async {
        let seen = Arc::new(Mutex::new(Vec::new()));
        let ticked = seen.clone();
        let module = clock().tick(move |ctx| {
            let ticked = ticked.clone();
            async move {
                ticked.lock().unwrap().push(ctx.timezone().to_string());
                Ok(())
            }
        });
        let app = TestApp::new(module).await;
        app.set_timezone("Pacific/Auckland").await;
        app.tick().await.unwrap();
        let by_hand = app.system_context().await.timezone().to_string();
        let ticked = seen.lock().unwrap().clone();
        assert_eq!(
            (ticked, by_hand),
            (
                vec!["Pacific/Auckland".to_string()],
                "Pacific/Auckland".to_string()
            )
        );
    });
}

#[test]
fn a_command_and_an_mcp_tool_get_the_set_zone() {
    run(async {
        let app = TestApp::new(clock()).await;
        app.admin().await;
        app.grant_to_public("clock").await;
        app.mcp_settings(true, true).await;
        app.set_timezone("Pacific/Auckland").await;
        let command = app.command("admin@club.example", &["zone"]).await;
        let call = json!({ "name": "zone", "arguments": {} });
        let tool = app.mcp("tools/call", call).await.body;
        assert_eq!(
            (command, tool["result"]["content"][0]["text"].clone()),
            (
                Ok("Pacific/Auckland".to_string()),
                json!("Pacific/Auckland")
            )
        );
    });
}

#[test]
fn a_route_fails_when_the_timezone_cannot_be_read() {
    run(async {
        let app = TestApp::new(clock()).await;
        let admin = app.admin().await;
        unreadable_timezone(&app).await;
        let answer = app.get(&admin, "/zone").await;
        assert_eq!(
            (answer.status, answer.body),
            (500, json!({ "reason": "internal" }))
        );
    });
}

#[test]
fn a_command_fails_saying_so_when_the_timezone_cannot_be_read() {
    run(async {
        let app = TestApp::new(clock()).await;
        app.admin().await;
        unreadable_timezone(&app).await;
        let answer = app.command("admin@club.example", &["zone"]).await;
        let error = answer.unwrap_err();
        assert!(error.starts_with("could not read the timezone"), "{error}");
    });
}

#[test]
fn an_mcp_call_fails_as_an_internal_error_when_the_timezone_cannot_be_read() {
    run(async {
        let app = TestApp::new(clock()).await;
        app.grant_to_public("clock").await;
        app.mcp_settings(true, true).await;
        unreadable_timezone(&app).await;
        let call = json!({ "name": "zone", "arguments": {} });
        let answer = app.mcp("tools/call", call).await.body;
        // JSON-RPC's internal error, not "there is no tool"
        assert_eq!(answer["error"]["code"], json!(-32603), "{answer}");
    });
}

#[test]
fn the_tick_fails_without_running_when_the_timezone_cannot_be_read() {
    run(async {
        let ran = Arc::new(Mutex::new(false));
        let ticked = ran.clone();
        let module = clock().tick(move |_| {
            *ticked.lock().unwrap() = true;
            async { Ok(()) }
        });
        let app = TestApp::new(module).await;
        unreadable_timezone(&app).await;
        let outcome = app.tick().await;
        assert_eq!(
            (outcome, *ran.lock().unwrap()),
            (Err("failed for: clock".to_string()), false)
        );
    });
}
