//! The routes of the `games` tile, called through skali's real router.

use skali_testing::{json, run, TestApp};

#[test]
fn whoever_has_the_tile_reads_about() {
    run(async {
        let app = TestApp::new(tile_games::module()).await;
        let user = app.user("bob@club.example").await;
        app.grant_to_logged_in("games").await;
        let answer = app.get(&user, "/about").await;
        assert_eq!(
            (answer.status, answer.body),
            (200, json!({ "tile": "games" }))
        );
    });
}

#[test]
fn a_user_without_the_tile_is_refused() {
    run(async {
        let app = TestApp::new(tile_games::module()).await;
        let user = app.user("bob@club.example").await;
        assert_eq!(app.get(&user, "/about").await.status, 403);
    });
}
