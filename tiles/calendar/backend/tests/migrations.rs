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
