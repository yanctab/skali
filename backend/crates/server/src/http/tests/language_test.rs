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
