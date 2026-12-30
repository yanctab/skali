//! The language in force as a module reads it from its context (ADR 0032 §7).

use super::*;

async fn language(ctx: Ctx) -> &'static str {
    ctx.language().code()
}

/// What a module's handler reads, asked through the router.
async fn read(state: &AppState) -> String {
    let request = Request::get("/api/modules/says/language")
        .body(Body::empty())
        .unwrap();
    let response = router(state.clone()).oneshot(request).await.unwrap();
    let body = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    String::from_utf8(body.to_vec()).unwrap()
}

#[tokio::test]
async fn a_module_reads_the_stored_language_else_the_panel_configs_else_english() {
    let db = crate::testdb::TestDb::new().await;
    let says = Module::new("says")
        .tile(Tile::new("says").available_with("says.read"))
        .permissions([Permission::new("read", Rule::Public)])
        .routes([Route::get("/language", "read", language)]);
    let mut state = AppState {
        modules: Arc::new(vec![says]),
        ..state_with_admin(&db, "correct horse").await
    };
    store::record_tiles_seen(&state.pool, &state.modules)
        .await
        .unwrap();
    store::add_grant(&state.pool, "says", &crate::auth::access::Grant::Public)
        .await
        .unwrap();

    let with_neither = read(&state).await;
    start_in_swedish(&mut state);
    let with_the_panel_configs = read(&state).await;
    let cookie = ann_cookie(&state).await;
    put_language(&state, &cookie, "en").await;
    let with_a_stored_choice = read(&state).await;

    assert_eq!(
        [with_neither, with_the_panel_configs, with_a_stored_choice],
        ["en", "sv", "en"]
    );
}

/// The title, and on the panel the description, of each tile in a list.
fn texts_of(tiles: &serde_json::Value) -> Vec<serde_json::Value> {
    let tiles = tiles.as_array().expect("a list of tiles");
    tiles
        .iter()
        .map(|tile| json!([tile["title"], tile["description"]]))
        .collect()
}

#[tokio::test]
async fn a_swedish_panel_and_the_admins_lists_give_a_tiles_swedish_texts_else_its_plain_ones() {
    let db = crate::testdb::TestDb::new().await;
    let says = Module::new("says")
        .tile(
            Tile::new("says")
                .title("Says")
                .description("Says things")
                .title_in("sv", "Säger")
                .description_in("sv", "Säger saker")
                .available_with("says.read")
                .route("/says"),
        )
        .tile(
            Tile::new("plain")
                .title("Plain")
                .description("Has one language")
                .available_with("says.read")
                .route("/plain"),
        )
        .permissions([Permission::new("read", Rule::Public).tile("says")]);
    let mut state = AppState {
        modules: Arc::new(vec![says]),
        ..state_with_admin(&db, "correct horse").await
    };
    state.layout = Arc::new(
        crate::panel_config::parse(
            br#"{"name": "Example Club", "language": "sv",
                 "tiles": [{"id": "says"}, {"id": "plain"}]}"#,
            &["says", "plain"],
        )
        .expect("a valid config"),
    );
    store::record_tiles_seen(&state.pool, &state.modules)
        .await
        .unwrap();
    for tile in ["says", "plain"] {
        store::add_grant(&state.pool, tile, &crate::auth::access::Grant::Public)
            .await
            .unwrap();
    }
    let cookie = ann_cookie(&state).await;

    let panel = json_get(&state, "/api/panel", &cookie).await;
    let admins = json_get(&state, "/api/admin/tiles", &cookie).await;
    let anns = json_get(&state, "/api/admin/users/1/tiles", &cookie).await;

    let swedish = json!(["Säger", "Säger saker"]);
    let plain = json!(["Plain", "Has one language"]);
    assert_eq!(
        [
            texts_of(&panel["sections"][0]["tiles"]),
            texts_of(&admins["tiles"]),
            texts_of(&anns["tiles"]),
        ],
        [
            vec![swedish, plain],
            vec![json!(["Säger", null]), json!(["Plain", null])],
            vec![json!(["Säger", null]), json!(["Plain", null])],
        ]
    );
}
