//! skali's one timezone, as a tile reads it through its context (ADR 0030).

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
