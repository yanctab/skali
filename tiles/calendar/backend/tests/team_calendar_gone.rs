//! The Team calendar is gone: the Club calendar's team dropdown does its job.

mod common;

use common::app;
use skali_module_api::serde_json::Value;
use skali_module_api::sqlx;
use skali_testing::run;

#[test]
fn the_build_has_no_team_calendar_tile_or_permission() {
    let module = tile_calendar::module();
    let tiles = module
        .tiles
        .iter()
        .filter(|tile| tile.id == "team-calendar");
    let permissions = module
        .permissions
        .iter()
        .filter(|permission| permission.action.ends_with("team.read"));
    assert_eq!((tiles.count(), permissions.count()), (0, 0));
}

#[test]
fn the_team_calendars_routes_are_not_found() {
    run(async {
        let (app, admin) = app().await;
        let mut statuses = Vec::new();
        for path in [
            "/team/events?team=P12",
            "/team/events/1/description",
            "/team/seasons",
            "/team/teams",
            "/team/may-edit",
            "/team/timezone",
            "/team/filter",
        ] {
            statuses.push(app.get(&admin, path).await.status);
        }
        let saved = app.send(&admin, "PUT", "/team/filter", Value::Null).await;
        statuses.push(saved.status);
        assert_eq!(statuses, [404; 8]);
    });
}

#[test]
fn the_migration_removes_the_team_calendars_grants_and_saved_filters() {
    run(async {
        let (app, _) = app().await;
        // What a deployment that had the tile holds, next to another tile's
        sqlx::raw_sql(
            "INSERT INTO skali.tile_settings (tile_id) VALUES ('team-calendar'), ('calendar')
             ON CONFLICT DO NOTHING;
             INSERT INTO skali.tile_grants (tile_id, grantee_kind)
             VALUES ('team-calendar', 'logged_in'), ('team-calendar', 'public'),
                    ('calendar', 'logged_in');
             INSERT INTO calendar.saved_filter (user_id, tile_id, filter)
             SELECT id, tile, '{}' FROM skali.users,
                    (VALUES ('team-calendar'), ('calendar')) AS tiles (tile)",
        )
        .execute(app.db())
        .await
        .unwrap();

        sqlx::raw_sql(include_str!("../migrations/0025_drop_team_calendar.sql"))
            .execute(app.db())
            .await
            .unwrap();

        let left: Vec<(String, String)> = sqlx::query_as(
            "SELECT 'grant', tile_id FROM skali.tile_grants
             UNION ALL SELECT 'setting', tile_id FROM skali.tile_settings
                       WHERE tile_id IN ('calendar', 'team-calendar')
             UNION ALL SELECT 'filter', tile_id FROM calendar.saved_filter
             ORDER BY 1, 2",
        )
        .fetch_all(app.db())
        .await
        .unwrap();
        let kept = ["filter", "grant", "setting"].map(|kind| (kind.into(), "calendar".into()));
        assert_eq!(left, kept);
    });
}
