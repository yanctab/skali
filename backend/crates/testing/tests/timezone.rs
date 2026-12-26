//! skali's one timezone, as a tile reads it through its context (ADR 0030).

use std::sync::{Arc, Mutex};

use skali_module_api::axum::Json;
use skali_module_api::{Ctx, Module, Permission, Route, Rule, Tile};
use skali_testing::{json, run, TestApp};

async fn zone(ctx: Ctx) -> Json<serde_json::Value> {
    Json(json!(ctx.timezone().name()))
}

fn clock() -> Module {
    Module::new("clock")
        .tile(Tile::new("clock").available_with("clock.read"))
        .permissions([Permission::new("read", Rule::LoggedIn)])
        .routes([Route::get("/zone", "read", zone)])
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
