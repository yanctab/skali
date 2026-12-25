//! Who reaches the `teams` tile, and what granting it gives.

use skali_testing::{json, run, TestApp};

const PLAYER: &str = "player@club.example";

#[test]
fn the_teams_are_read_only_by_those_who_have_the_tile() {
    run(async {
        let app = TestApp::new(tile_teams::module()).await;
        let member = app.user(PLAYER).await;
        let visitor = app.anonymous();
        let mut answers = Vec::new();
        answers.push((
            app.get(&member, "/teams").await.status,
            app.get(&visitor, "/teams").await.status,
        ));
        app.grant_to_user("teams", PLAYER).await;
        answers.push((
            app.get(&member, "/teams").await.status,
            app.get(&visitor, "/teams").await.status,
        ));
        app.grant_to_public("teams").await;
        answers.push((
            app.get(&member, "/teams").await.status,
            app.get(&visitor, "/teams").await.status,
        ));
        assert_eq!(answers, [(403, 401), (200, 401), (200, 200)]);
    });
}

#[test]
fn the_teams_tile_gives_nothing_of_the_settings() {
    run(async {
        let app = TestApp::new(tile_teams::module()).await;
        let member = app.user(PLAYER).await;
        app.grant_to_user("teams", PLAYER).await;
        app.grant_to_public("teams").await;
        let visitor = app.anonymous();
        assert_eq!(
            (
                app.get(&member, "/admin/source").await.status,
                app.get(&visitor, "/admin/source").await.status,
            ),
            (403, 401)
        );
    });
}

#[test]
fn a_user_without_the_permission_is_refused_the_teams_of_the_settings_page() {
    run(async {
        let app = TestApp::new(tile_teams::module()).await;
        let member = app.user(PLAYER).await;
        app.grant_to_user("teams", PLAYER).await;
        let mut answers = Vec::new();
        for (method, path) in [
            ("GET", "/admin/teams"),
            ("POST", "/admin/teams"),
            ("PUT", "/admin/teams/1"),
            ("DELETE", "/admin/teams/1"),
            ("POST", "/admin/teams/1/restore"),
        ] {
            answers.push(app.send(&member, method, path, json!({})).await.status);
        }
        assert_eq!(answers, [403, 403, 403, 403, 403]);
    });
}
