//! The migrations of the calendar, on a database that has been in use.

use skali_module_api::sqlx;
use skali_testing::{run, TestApp};

/// The `games` module is gone from the build, so its data is left to the
/// calendar to drop.
#[test]
fn the_schema_of_the_old_games_module_is_dropped_with_its_data() {
    run(async {
        let app = TestApp::new(tile_calendar::module()).await;
        sqlx::raw_sql(
            "CREATE SCHEMA games;
             CREATE TABLE games.season (id bigint PRIMARY KEY);
             INSERT INTO games.season VALUES (1);",
        )
        .execute(app.db())
        .await
        .unwrap();

        let module = tile_calendar::module();
        let drop = module
            .migrations
            .iter()
            .find(|migration| migration.description == "drop games")
            .expect("the calendar has a migration that drops games");
        sqlx::raw_sql(&drop.sql).execute(app.db()).await.unwrap();

        let left: bool = sqlx::query_scalar("SELECT to_regnamespace('games') IS NOT NULL")
            .fetch_one(app.db())
            .await
            .unwrap();
        assert!(!left, "schema games is still there");
    });
}

#[test]
fn the_timezone_of_a_stored_source_is_dropped() {
    run(async {
        let app = TestApp::new(tile_calendar::module()).await;
        sqlx::raw_sql(
            r#"INSERT INTO calendar.source (name, kind, settings)
               VALUES ('club', 'svenskalag',
                   '{"url": "https://calendar.example/a", "timezone": "Europe/Helsinki"}')"#,
        )
        .execute(app.db())
        .await
        .unwrap();

        let module = tile_calendar::module();
        let drop = module
            .migrations
            .iter()
            .find(|migration| migration.description == "drop source timezone")
            .expect("the calendar has a migration that drops the sources' timezone");
        sqlx::raw_sql(&drop.sql).execute(app.db()).await.unwrap();

        let settings: String = sqlx::query_scalar("SELECT settings::text FROM calendar.source")
            .fetch_one(app.db())
            .await
            .unwrap();
        assert_eq!(settings, r#"{"url": "https://calendar.example/a"}"#);
    });
}

#[test]
fn whoever_holds_calendar_admin_is_given_weekend_post_admin_once() {
    run(async {
        let app = TestApp::new(tile_calendar::module()).await;
        app.admin().await;
        app.user("bob@club.example").await;
        app.grant_to_user("calendar-admin", "bob@club.example")
            .await;
        app.grant_to_group("calendar-admin", "office").await;
        // The migration runs before the tiles of its build are recorded
        sqlx::raw_sql("DELETE FROM skali.tile_settings WHERE tile_id = 'weekend-post-admin'")
            .execute(app.db())
            .await
            .unwrap();

        let module = tile_calendar::module();
        let give = module
            .migrations
            .iter()
            .find(|migration| migration.description == "weekend post admin grants")
            .expect("the calendar has a migration that gives the new tile");
        for _ in 0..2 {
            sqlx::raw_sql(&give.sql).execute(app.db()).await.unwrap();
        }

        let grants = |tile: &'static str| {
            sqlx::query_as::<_, (String, Option<i64>, Option<i64>)>(
                "SELECT grantee_kind, group_id, user_id FROM skali.tile_grants
                 WHERE tile_id = $1 ORDER BY grantee_kind",
            )
            .bind(tile)
            .fetch_all(app.db())
        };
        let given = grants("weekend-post-admin").await.unwrap();
        assert_eq!(
            (given.len(), given),
            (2, grants("calendar-admin").await.unwrap())
        );
    });
}

#[test]
fn the_teams_already_in_the_calendar_are_given_colours() {
    run(async {
        let app = TestApp::new(tile_calendar::module()).await;
        sqlx::raw_sql(
            "DROP TABLE calendar.team_colour;
             INSERT INTO calendar.event (origin, kind, status, team, title, starts_at, ends_at,
                 all_day, gathers_at, venue, description)
             SELECT 'manual', 'match', 'scheduled', team, 'A game', now(), now(), false, now(),
                 '', ''
             FROM unnest(ARRAY['P12', 'F11', 'P12', '']) AS team;",
        )
        .execute(app.db())
        .await
        .unwrap();

        let module = tile_calendar::module();
        let colour = module
            .migrations
            .iter()
            .find(|migration| migration.description == "team colour")
            .expect("the calendar has a migration that adds the teams' colours");
        // As the server runs it, with the module's schema first
        let sql = format!("SET LOCAL search_path TO calendar; {}", colour.sql);
        sqlx::raw_sql(&sql).execute(app.db()).await.unwrap();

        let given: Vec<(String, i16)> =
            sqlx::query_as("SELECT team, colour FROM calendar.team_colour ORDER BY colour")
                .fetch_all(app.db())
                .await
                .unwrap();
        assert_eq!(given, [("F11".to_string(), 1), ("P12".to_string(), 2)]);
    });
}
