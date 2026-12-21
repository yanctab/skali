//! Applies the migrations of the platform and of every module.

use std::fmt;

use sha2::{Digest, Sha256};
use skali_module_api::{Migration, Module};
use sqlx::{Connection, Executor, PgConnection};

/// The module id the platform's own migrations are recorded under, and
/// the name of the platform schema.
const PLATFORM: &str = "skali";

/// The key of the advisory lock that serializes migration runs.
const LOCK_KEY: i64 = 0x736b_616c_6931;

/// The platform's own migrations. Version 1 creates the history table.
fn platform_migrations() -> Vec<Migration> {
    vec![Migration::new(
        1,
        "create the migration history",
        "CREATE TABLE skali.migration_history (
            module text NOT NULL,
            version integer NOT NULL,
            description text NOT NULL,
            checksum text NOT NULL,
            applied_at timestamptz NOT NULL DEFAULT now(),
            PRIMARY KEY (module, version)
        );",
    )]
}

/// What a run applied: module id, version and description, in order.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Report {
    pub applied: Vec<(String, u32, String)>,
}

#[derive(Debug)]
pub struct MigrateError {
    pub module: String,
    pub version: Option<u32>,
    pub source: sqlx::Error,
}

impl fmt::Display for MigrateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.version {
            Some(version) => write!(
                f,
                "migration {version} of module {} failed: {}",
                self.module, self.source
            ),
            None => write!(
                f,
                "migrating module {} failed: {}",
                self.module, self.source
            ),
        }
    }
}

impl std::error::Error for MigrateError {}

/// Applies every pending migration of the platform and then of each
/// module, in the order given, on one connection.
///
/// A Postgres advisory lock held for the whole run lets only one run
/// at a time apply migrations.
pub async fn migrate(conn: &mut PgConnection, modules: &[Module]) -> Result<Report, MigrateError> {
    let locked = |source| MigrateError {
        module: PLATFORM.to_string(),
        version: None,
        source,
    };
    sqlx::query("SELECT pg_advisory_lock($1)")
        .bind(LOCK_KEY)
        .execute(&mut *conn)
        .await
        .map_err(locked)?;
    let result = migrate_locked(conn, modules).await;
    let unlocked = sqlx::query("SELECT pg_advisory_unlock($1)")
        .bind(LOCK_KEY)
        .execute(&mut *conn)
        .await;
    let report = result?;
    unlocked.map_err(locked)?;
    Ok(report)
}

/// Whether any migration of the platform or of a module is not applied yet.
pub async fn pending(conn: &mut PgConnection, modules: &[Module]) -> Result<bool, MigrateError> {
    let platform = platform_migrations();
    let sets = std::iter::once((PLATFORM, platform.as_slice())).chain(
        modules
            .iter()
            .map(|m| (m.id.as_str(), m.migrations.as_slice())),
    );
    for (module, migrations) in sets {
        let applied = applied_versions(conn, module)
            .await
            .map_err(|source| MigrateError {
                module: module.to_string(),
                version: None,
                source,
            })?;
        if migrations.iter().any(|m| !applied.contains(&m.version)) {
            return Ok(true);
        }
    }
    Ok(false)
}

async fn migrate_locked(
    conn: &mut PgConnection,
    modules: &[Module],
) -> Result<Report, MigrateError> {
    let mut report = Report::default();
    apply(conn, PLATFORM, &platform_migrations(), &mut report).await?;
    for module in modules {
        apply(conn, &module.id, &module.migrations, &mut report).await?;
    }
    Ok(report)
}

fn checksum(sql: &str) -> String {
    Sha256::digest(sql.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// The versions of a module already recorded in the history. Before the
/// platform's first migration there is no history table, so nothing.
async fn applied_versions(conn: &mut PgConnection, module: &str) -> Result<Vec<u32>, sqlx::Error> {
    let exists: bool =
        sqlx::query_scalar("SELECT to_regclass('skali.migration_history') IS NOT NULL")
            .fetch_one(&mut *conn)
            .await?;
    if !exists {
        return Ok(Vec::new());
    }
    let versions: Vec<i32> =
        sqlx::query_scalar("SELECT version FROM skali.migration_history WHERE module = $1")
            .bind(module)
            .fetch_all(&mut *conn)
            .await?;
    Ok(versions.into_iter().map(|version| version as u32).collect())
}

async fn apply(
    conn: &mut PgConnection,
    module: &str,
    migrations: &[Migration],
    report: &mut Report,
) -> Result<(), MigrateError> {
    let fail = |version, source| MigrateError {
        module: module.to_string(),
        version,
        source,
    };
    conn.execute(format!(r#"CREATE SCHEMA IF NOT EXISTS "{module}""#).as_str())
        .await
        .map_err(|e| fail(None, e))?;
    let applied = applied_versions(conn, module)
        .await
        .map_err(|e| fail(None, e))?;
    for migration in migrations
        .iter()
        .filter(|migration| !applied.contains(&migration.version))
    {
        let mut tx = conn
            .begin()
            .await
            .map_err(|e| fail(Some(migration.version), e))?;
        tx.execute(format!(r#"SET LOCAL search_path TO "{module}""#).as_str())
            .await
            .map_err(|e| fail(Some(migration.version), e))?;
        tx.execute(migration.sql.as_str())
            .await
            .map_err(|e| fail(Some(migration.version), e))?;
        sqlx::query(
            "INSERT INTO skali.migration_history (module, version, description, checksum)
             VALUES ($1, $2, $3, $4)",
        )
        .bind(module)
        .bind(migration.version as i32)
        .bind(&migration.description)
        .bind(checksum(&migration.sql))
        .execute(&mut *tx)
        .await
        .map_err(|e| fail(Some(migration.version), e))?;
        tx.commit()
            .await
            .map_err(|e| fail(Some(migration.version), e))?;
        report.applied.push((
            module.to_string(),
            migration.version,
            migration.description.clone(),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testdb::TestDb;
    use skali_module_api::{Migration, Module};
    use sqlx::Row;

    fn club() -> Module {
        Module::new("club").migrations([Migration::new(
            1,
            "create teams",
            "CREATE TABLE team (id serial PRIMARY KEY, name text NOT NULL);",
        )])
    }

    #[tokio::test]
    async fn a_tile_table_with_an_unqualified_name_lands_in_the_tiles_schema() {
        let db = TestDb::new().await;
        let mut conn = db.connect().await;
        migrate(&mut conn, &[club()]).await.unwrap();
        let schema: String = sqlx::query(
            "SELECT table_schema FROM information_schema.tables WHERE table_name = 'team'",
        )
        .fetch_one(&mut conn)
        .await
        .unwrap()
        .get(0);
        assert_eq!(schema, "club");
    }

    #[tokio::test]
    async fn a_tile_table_can_hold_a_foreign_key_to_the_platform_schema() {
        let db = TestDb::new().await;
        let mut conn = db.connect().await;
        let module = Module::new("club").migrations([Migration::new(
            1,
            "create notes",
            "CREATE TABLE note (
                module text NOT NULL,
                version integer NOT NULL,
                FOREIGN KEY (module, version) REFERENCES skali.migration_history (module, version)
            );",
        )]);
        assert!(migrate(&mut conn, &[module]).await.is_ok());
    }

    #[tokio::test]
    async fn migrations_are_pending_before_a_run_and_not_after() {
        let db = TestDb::new().await;
        let mut conn = db.connect().await;
        let before = pending(&mut conn, &[club()]).await.unwrap();
        migrate(&mut conn, &[club()]).await.unwrap();
        let after = pending(&mut conn, &[club()]).await.unwrap();
        assert_eq!((before, after), (true, false));
    }

    #[tokio::test]
    async fn a_second_run_applies_nothing() {
        let db = TestDb::new().await;
        let mut conn = db.connect().await;
        migrate(&mut conn, &[club()]).await.unwrap();
        let report = migrate(&mut conn, &[club()]).await.unwrap();
        assert_eq!(report, Report::default());
    }

    #[tokio::test]
    async fn a_failing_migration_rolls_back_only_itself_and_stops_the_run() {
        let db = TestDb::new().await;
        let mut conn = db.connect().await;
        let module = Module::new("club").migrations([
            Migration::new(1, "create teams", "CREATE TABLE team (id int);"),
            Migration::new(
                2,
                "breaks halfway",
                "CREATE TABLE half (id int); SELECT * FROM missing;",
            ),
            Migration::new(3, "never runs", "CREATE TABLE never (id int);"),
        ]);
        let error = migrate(&mut conn, &[module]).await.unwrap_err();
        assert_eq!((error.module.as_str(), error.version), ("club", Some(2)));
        let tables: Vec<String> = sqlx::query_scalar(
            "SELECT table_name::text FROM information_schema.tables
             WHERE table_schema = 'club' ORDER BY table_name",
        )
        .fetch_all(&mut conn)
        .await
        .unwrap();
        assert_eq!(tables, ["team"]);
    }

    #[tokio::test]
    async fn two_concurrent_runs_apply_each_migration_exactly_once() {
        let db = TestDb::new().await;
        let (mut first, mut second) = (db.connect().await, db.connect().await);
        let modules = [club()];
        let (a, b) = tokio::join!(
            migrate(&mut first, &modules),
            migrate(&mut second, &modules)
        );
        let applied = a.unwrap().applied.len() + b.unwrap().applied.len();
        // the platform's migration 1 and the club's migration 1
        assert_eq!(applied, 2);
    }

    #[tokio::test]
    async fn the_report_lists_the_applied_migrations_per_module() {
        let db = TestDb::new().await;
        let mut conn = db.connect().await;
        let shop = Module::new("shop").migrations([Migration::new(
            1,
            "create items",
            "CREATE TABLE item ();",
        )]);
        let report = migrate(&mut conn, &[club(), shop]).await.unwrap();
        let expected = [
            ("skali", 1, "create the migration history"),
            ("club", 1, "create teams"),
            ("shop", 1, "create items"),
        ]
        .map(|(module, version, description)| {
            (module.to_string(), version, description.to_string())
        });
        assert_eq!(report.applied, expected);
    }

    #[tokio::test]
    async fn the_history_holds_a_row_per_applied_migration() {
        let db = TestDb::new().await;
        let mut conn = db.connect().await;
        migrate(&mut conn, &[club()]).await.unwrap();
        let rows: Vec<(String, i32, String, String, bool)> = sqlx::query_as(
            "SELECT module, version, description, checksum, applied_at <= now()
             FROM skali.migration_history ORDER BY module",
        )
        .fetch_all(&mut conn)
        .await
        .unwrap();
        let sql = club().migrations[0].sql.clone();
        assert_eq!(
            rows[0],
            (
                "club".to_string(),
                1,
                "create teams".to_string(),
                checksum(&sql),
                true
            )
        );
        assert_eq!(rows.len(), 2);
    }
}
