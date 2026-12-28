//! A tile's note on its card, through the panel's route (ADR 0034 §1).

use super::*;
use skali_module_api::{NoteTone, TileNote};
use std::time::{Duration, Instant};

async fn note(ctx: Ctx) -> Option<TileNote> {
    let who = if ctx.actor().user().is_some() {
        "You"
    } else {
        "A visitor"
    };
    Some(TileNote {
        text: who.to_string(),
        tone: NoteTone::Attention,
    })
}

async fn slow(ctx: Ctx) -> Option<TileNote> {
    tokio::time::sleep(Duration::from_secs(30)).await;
    note(ctx).await
}

async fn broken(_: Ctx) -> Option<TileNote> {
    panic!("the hook failed")
}

async fn long(_: Ctx) -> Option<TileNote> {
    Some(TileNote {
        text: "å".repeat(61),
        tone: NoteTone::Neutral,
    })
}

/// The state of a build of this one module, its tiles granted to the public.
async fn state(db: &crate::testdb::TestDb, module: Module) -> AppState {
    let modules = vec![module];
    let state = AppState {
        layout: Arc::new(PanelLayout::of_all(&modules)),
        modules: Arc::new(modules),
        ..state_with_admin(db, "correct horse").await
    };
    store::record_tiles_seen(&state.pool, &state.modules)
        .await
        .unwrap();
    for tile in &state.modules[0].tiles {
        store::add_grant(&state.pool, &tile.id, &crate::auth::access::Grant::Public)
            .await
            .unwrap();
    }
    state
}

fn module(tiles: &[&str]) -> Module {
    tiles.iter().fold(
        Module::new("says").permissions([Permission::new("read", Rule::Public)]),
        |module, id| {
            module.tile(
                Tile::new(*id)
                    .available_with("says.read")
                    .route(format!("/{id}")),
            )
        },
    )
}

/// The note of each tile on the panel.
async fn notes(state: &AppState, cookie: Option<&str>) -> Vec<(String, serde_json::Value)> {
    let mut request = Request::get("/api/panel");
    if let Some(cookie) = cookie {
        request = request.header(header::COOKIE, cookie);
    }
    let response = router(state.clone())
        .oneshot(request.body(Body::empty()).unwrap())
        .await
        .unwrap();
    panel_tiles(&body_of(response).await)
        .map(|tile| {
            let id = tile["id"].as_str().unwrap().to_string();
            (id, tile["note"].clone())
        })
        .collect()
}

#[tokio::test]
async fn a_tile_says_its_note_to_whoever_looks_at_the_panel() {
    let db = crate::testdb::TestDb::new().await;
    let state = state(&db, module(&["says", "silent"]).tile_note("says", note)).await;
    let bob = bob_cookie(&state).await;

    let seen = [notes(&state, None).await, notes(&state, Some(&bob)).await];

    let said = |text: &str| {
        let note = json!({ "text": text, "tone": "attention" });
        vec![
            ("says".to_string(), note),
            ("silent".to_string(), json!(null)),
        ]
    };
    assert_eq!(seen, [said("A visitor"), said("You")]);
}

#[tokio::test]
async fn a_slow_or_failing_hook_leaves_the_panel_as_without_it() {
    let db = crate::testdb::TestDb::new().await;
    let tiles = ["slow", "broken"];
    let hooked = module(&tiles)
        .tile_note("slow", slow)
        .tile_note("broken", broken);
    let with = state(&db, hooked).await;
    let without = AppState {
        modules: Arc::new(vec![module(&tiles)]),
        ..with.clone()
    };

    let asked = Instant::now();
    let answered = notes(&with, None).await;

    assert!(asked.elapsed() < Duration::from_secs(5));
    assert_eq!(answered, notes(&without, None).await);
}

#[tokio::test]
async fn a_tile_that_is_switched_off_is_not_asked_for_its_note() {
    let db = crate::testdb::TestDb::new().await;
    let state = state(&db, module(&["says"]).tile_note("says", note)).await;
    store::set_tile_enabled(&state.pool, "says", false)
        .await
        .unwrap();
    let ann = session_cookie(&login_as_ann(&state).await);

    let seen = notes(&state, ann.split(';').next()).await;

    assert_eq!(seen, [("says".to_string(), json!(null))]);
}

#[tokio::test]
async fn a_note_over_sixty_characters_is_cut_with_an_ellipsis() {
    let db = crate::testdb::TestDb::new().await;
    let state = state(&db, module(&["says"]).tile_note("says", long)).await;

    let seen = notes(&state, None).await;

    assert_eq!(seen[0].1["text"], json!(format!("{}…", "å".repeat(59))));
}
