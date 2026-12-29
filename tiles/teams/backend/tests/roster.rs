//! What `teams` offers other modules as `teams.roster` (ADR 0036 §5).

use skali_module_api::{sqlx, AskError};
use skali_testing::{run, TestApp};
use tile_teams_api::{Coach, Roster, Team};

#[test]
fn the_roster_has_the_active_teams_with_their_coaches_and_linked_users() {
    run(async {
        let app = TestApp::new(tile_teams::module()).await;
        let bo = app.register_user("Bo Berg").await;
        sqlx::raw_sql(
            "INSERT INTO teams.team (name, origin, source_ref, group_heading, position, status)
             VALUES ('Youth Red', 'svenskalag', '/youth-red', 'Youth', 0, 'active'),
                    ('Youth Gone', 'svenskalag', '/youth-gone', 'Youth', 1, 'delisted'),
                    ('Seniors', 'manual', NULL, '', 0, 'active');
             INSERT INTO teams.coach (team_id, name, role, origin, position)
             SELECT id, 'Bo Berg', 'Tränare', 'svenskalag', 0 FROM teams.team
             WHERE name = 'Youth Red';
             INSERT INTO teams.coach (team_id, name, role, origin, position)
             SELECT id, 'Ann Berg', 'Tränare', 'manual', 0 FROM teams.team
             WHERE name = 'Youth Red';",
        )
        .execute(app.db())
        .await
        .unwrap();
        sqlx::query("UPDATE teams.coach SET user_id = $1 WHERE name = 'Bo Berg'")
            .bind(bo)
            .execute(app.db())
            .await
            .unwrap();
        let id = |name: &'static str| {
            sqlx::query_scalar::<_, i64>("SELECT id FROM teams.team WHERE name = $1")
                .bind(name)
                .fetch_one(app.db())
        };
        let coach = |name: &str, user| Coach {
            name: name.to_string(),
            user,
        };
        assert_eq!(
            app.offered(Roster).await,
            [
                Team {
                    id: id("Youth Red").await.unwrap(),
                    name: "Youth Red".to_string(),
                    group: "Youth".to_string(),
                    coaches: vec![coach("Bo Berg", Some(bo)), coach("Ann Berg", None)],
                },
                Team {
                    id: id("Seniors").await.unwrap(),
                    name: "Seniors".to_string(),
                    group: String::new(),
                    coaches: Vec::new(),
                },
            ]
        );
    });
}

#[test]
fn a_module_that_does_not_declare_the_need_cannot_ask() {
    run(async {
        let app = TestApp::new(tile_teams::module()).await;
        let asked = app.system_context().await.ask(Roster).await;
        assert!(
            matches!(asked, Err(AskError::NotNeeded("teams.roster"))),
            "{asked:?}"
        );
    });
}
