//! `ctx.users().holding`: who holds one of a module's own tiles (ADR 0037 §4).

use super::*;
use crate::auth::access::Grant;
use crate::auth::{admin, store};
use skali_module_api::{UserId, UsersError};

/// A module with a tile for those who handle games.
fn games() -> Module {
    Module::new("games")
        .tile(Tile::new("games-handle").available_with("games.handle"))
        .permissions([Permission::new("handle", Rule::LoggedIn)])
}

/// skali with these modules and the admin ann.
async fn skali_with(db: &crate::testdb::TestDb, modules: Vec<Module>) -> AppState {
    let mut state = state_with_admin(db, "correct horse").await;
    state.modules = Arc::new(modules);
    store::record_tiles_seen(&state.pool, &state.modules)
        .await
        .unwrap();
    state
}

async fn ann(state: &AppState) -> UserId {
    sqlx::query_scalar("SELECT id FROM skali.users WHERE is_admin")
        .fetch_one(&state.pool)
        .await
        .unwrap()
}

/// A registered user of this name.
async fn user(state: &AppState, name: &str) -> UserId {
    let ann = ann(state).await;
    admin::register(&state.pool, ann, name, None)
        .await
        .unwrap()
        .id
}

async fn grant(state: &AppState, grant: Grant) {
    let added = store::add_grant(&state.pool, "games-handle", &grant)
        .await
        .unwrap();
    assert!(added, "{grant:?}");
}

/// The group `handlers` with these members.
async fn handlers(state: &AppState, members: &[UserId]) {
    store::create_group(&state.pool, "handlers", "Handlers")
        .await
        .unwrap();
    for member in members {
        store::add_member(&state.pool, "handlers", *member)
            .await
            .unwrap();
    }
}

/// The names `games` gets when it asks who holds this tile.
async fn holding(state: &AppState, tile: &str) -> Result<Vec<String>, UsersError> {
    let ctx = crate::http::system_context(state.clone(), "games".to_string())
        .await
        .unwrap();
    let users = ctx.users().holding(tile).await?;
    Ok(users.into_iter().map(|user| user.name).collect())
}

#[tokio::test]
async fn a_user_granted_the_tile_directly_is_listed() {
    let db = crate::testdb::TestDb::new().await;
    let state = skali_with(&db, vec![games()]).await;
    let bo = user(&state, "Bo").await;
    user(&state, "Cy").await;
    grant(&state, Grant::User(bo)).await;
    assert_eq!(
        holding(&state, "games-handle").await,
        Ok(vec!["Bo".to_string()])
    );
}

#[tokio::test]
async fn a_user_in_a_granted_group_is_listed_once_with_a_direct_grant_too() {
    let db = crate::testdb::TestDb::new().await;
    let state = skali_with(&db, vec![games()]).await;
    let bo = user(&state, "Bo").await;
    let cy = user(&state, "Cy").await;
    user(&state, "Dee").await;
    handlers(&state, &[bo, cy]).await;
    grant(&state, Grant::Group("handlers".to_string())).await;
    grant(&state, Grant::User(bo)).await;
    assert_eq!(
        holding(&state, "games-handle").await,
        Ok(vec!["Bo".to_string(), "Cy".to_string()])
    );
}

#[tokio::test]
async fn every_user_is_listed_once_when_all_logged_in_users_are_granted() {
    let db = crate::testdb::TestDb::new().await;
    let state = skali_with(&db, vec![games()]).await;
    let bo = user(&state, "Bo").await;
    user(&state, "Cy").await;
    grant(&state, Grant::User(bo)).await;
    grant(&state, Grant::LoggedIn).await;
    assert_eq!(
        holding(&state, "games-handle").await,
        Ok(vec!["ann".to_string(), "Bo".to_string(), "Cy".to_string()])
    );
}

#[tokio::test]
async fn an_admin_is_listed_only_with_a_grant() {
    let db = crate::testdb::TestDb::new().await;
    let state = skali_with(&db, vec![games()]).await;
    let before = holding(&state, "games-handle").await;
    let ann = ann(&state).await;
    grant(&state, Grant::User(ann)).await;
    assert_eq!(
        (before, holding(&state, "games-handle").await),
        (Ok(vec![]), Ok(vec!["ann".to_string()]))
    );
}

#[tokio::test]
async fn a_deleted_user_is_not_listed() {
    let db = crate::testdb::TestDb::new().await;
    let state = skali_with(&db, vec![games()]).await;
    let cookie = ann_cookie(&state).await;
    let bo = user(&state, "Bo").await;
    grant(&state, Grant::LoggedIn).await;
    let path = format!("/api/admin/users/{bo}");
    let (status, _) = send_json(&state, "DELETE", &path, &cookie, json!(null)).await;
    assert_eq!(
        (status, holding(&state, "games-handle").await),
        (StatusCode::NO_CONTENT, Ok(vec!["ann".to_string()]))
    );
}

#[tokio::test]
async fn a_user_who_loses_the_grant_or_leaves_the_group_is_no_longer_listed() {
    let db = crate::testdb::TestDb::new().await;
    let state = skali_with(&db, vec![games()]).await;
    let bo = user(&state, "Bo").await;
    let cy = user(&state, "Cy").await;
    handlers(&state, &[cy]).await;
    grant(&state, Grant::Group("handlers".to_string())).await;
    grant(&state, Grant::User(bo)).await;
    let before = holding(&state, "games-handle").await;
    store::remove_grant(&state.pool, "games-handle", &Grant::User(bo))
        .await
        .unwrap();
    store::remove_member(&state.pool, "handlers", cy)
        .await
        .unwrap();
    assert_eq!(
        (before, holding(&state, "games-handle").await),
        (Ok(vec!["Bo".to_string(), "Cy".to_string()]), Ok(vec![]))
    );
}

#[tokio::test]
async fn a_module_may_not_ask_who_holds_another_modules_tile() {
    let db = crate::testdb::TestDb::new().await;
    let news = Module::new("news")
        .tile(Tile::new("news").available_with("news.read"))
        .permissions([Permission::new("read", Rule::LoggedIn)]);
    let state = skali_with(&db, vec![games(), news]).await;
    assert_eq!(
        holding(&state, "news").await.map_err(|why| why.to_string()),
        Err("a module may ask only who holds its own tiles".to_string())
    );
}

#[tokio::test]
async fn an_mcp_tool_cannot_ask_who_holds_a_tile() {
    let db = crate::testdb::TestDb::new().await;
    let tool = skali_module_api::Tool::new(
        "handlers",
        "Handlers",
        json!({}),
        "handle",
        |ctx, _| async move {
            ctx.users()
                .holding("games-handle")
                .await
                .map(|users| json!(users))
                .map_err(|why| why.to_string())
        },
    );
    let state = skali_with(&db, vec![games().tools([tool])]).await;
    let answer = crate::mcp::call(&state, Some("ann@club.example"), "handlers", "{}").await;
    let refused = "the users are not available to MCP tools";
    assert!(
        answer.as_ref().is_err_and(|why| why.contains(refused)),
        "{answer:?}"
    );
}
