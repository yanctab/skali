//! Applies the migrations of the platform and of every module.

use std::fmt;
use std::time::Duration;

use sha2::{Digest, Sha256};
use skali_module_api::{Migration, Module};
use sqlx::{Connection, Executor, PgConnection};

/// The module id the platform's own migrations are recorded under, and
/// the name of the platform schema.
const PLATFORM: &str = "skali";

/// The key of the advisory lock that serializes migration runs.
const LOCK_KEY: i64 = 0x736b_616c_6931;

/// The key of the advisory lock that keeps migrations and ticks apart: a
/// tick holds it shared, a migration run alone.
const TICK_LOCK_KEY: i64 = 0x736b_616c_6932;

/// How long one run waits for the running ticks. `just cluster-up` gives
/// Helm 10 minutes, which one such wait fits in.
const TICK_WAIT: Duration = Duration::from_secs(5 * 60);

/// Postgres's error code for a lock not granted within `lock_timeout`.
const LOCK_NOT_AVAILABLE: &str = "55P03";

/// Takes a tick's share of the lock, held until `conn` ends. Gives false,
/// without waiting, while a migration runs or waits.
pub(crate) async fn lock_for_tick(conn: &mut PgConnection) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar("SELECT pg_try_advisory_lock_shared($1)")
        .bind(TICK_LOCK_KEY)
        .fetch_one(conn)
        .await
}

/// The platform's own migrations. Version 1 creates the history table.
pub(crate) fn platform_migrations() -> Vec<Migration> {
    vec![
        Migration::new(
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
        ),
        Migration::new(
            2,
            "create users, credentials, one-time links and sessions",
            "CREATE TABLE skali.users (
                id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
                email text NOT NULL UNIQUE,
                display_name text NOT NULL,
                is_admin boolean NOT NULL DEFAULT false,
                status text NOT NULL DEFAULT 'active',
                created_at timestamptz NOT NULL DEFAULT now(),
                created_by bigint REFERENCES skali.users (id),
                updated_at timestamptz NOT NULL DEFAULT now(),
                updated_by bigint REFERENCES skali.users (id),
                last_login_at timestamptz
            );
            CREATE TABLE skali.password_credentials (
                user_id bigint PRIMARY KEY REFERENCES skali.users (id),
                hash text NOT NULL,
                set_at timestamptz NOT NULL DEFAULT now()
            );
            CREATE TABLE skali.one_time_links (
                id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
                secret_hash text NOT NULL UNIQUE,
                purpose text NOT NULL,
                user_id bigint NOT NULL REFERENCES skali.users (id),
                expires_at timestamptz NOT NULL,
                used_at timestamptz,
                cancelled_at timestamptz,
                created_at timestamptz NOT NULL DEFAULT now(),
                created_by bigint REFERENCES skali.users (id)
            );
            CREATE TABLE skali.sessions (
                id_hash text PRIMARY KEY,
                user_id bigint NOT NULL REFERENCES skali.users (id),
                created_at timestamptz NOT NULL,
                last_used_at timestamptz NOT NULL,
                expires_at timestamptz NOT NULL,
                stay_logged_in boolean NOT NULL DEFAULT false,
                user_agent text,
                ip text,
                ended_at timestamptz
            );",
        ),
        Migration::new(
            3,
            "create the login throttle counters",
            "CREATE TABLE skali.login_throttle (
                kind text NOT NULL,
                key text NOT NULL,
                failures integer NOT NULL,
                last_failure_at timestamptz NOT NULL,
                PRIMARY KEY (kind, key)
            );",
        ),
        Migration::new(
            4,
            "create the audit log",
            "CREATE TABLE skali.audit_log (
                id bigserial PRIMARY KEY,
                at timestamptz NOT NULL DEFAULT now(),
                actor_kind text NOT NULL,
                actor_user_id bigint REFERENCES skali.users (id),
                action text NOT NULL,
                target_kind text,
                target_id text,
                details jsonb NOT NULL DEFAULT '{}',
                ip inet
            );",
        ),
        Migration::new(
            5,
            "create groups and their members",
            "CREATE TABLE skali.groups (
                id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
                name text NOT NULL UNIQUE CHECK (name <> 'admin'),
                title text NOT NULL
            );
            CREATE TABLE skali.group_members (
                group_id bigint NOT NULL REFERENCES skali.groups (id) ON DELETE CASCADE,
                user_id bigint NOT NULL REFERENCES skali.users (id),
                PRIMARY KEY (group_id, user_id)
            );",
        ),
        Migration::new(
            6,
            "create tile settings and tile grants",
            "CREATE TABLE skali.tile_settings (
                tile_id text PRIMARY KEY,
                enabled boolean NOT NULL DEFAULT true,
                visibility text,
                position integer,
                first_seen_at timestamptz NOT NULL DEFAULT now()
            );
            CREATE TABLE skali.tile_grants (
                id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
                tile_id text NOT NULL REFERENCES skali.tile_settings (tile_id),
                grantee_kind text NOT NULL CHECK (grantee_kind IN ('group', 'logged_in', 'public')),
                group_id bigint REFERENCES skali.groups (id) ON DELETE CASCADE
            );
            CREATE UNIQUE INDEX tile_grants_kind_unique
                ON skali.tile_grants (tile_id, grantee_kind) WHERE group_id IS NULL;
            CREATE UNIQUE INDEX tile_grants_group_unique
                ON skali.tile_grants (tile_id, group_id) WHERE group_id IS NOT NULL;",
        ),
        Migration::new(
            7,
            "create scoped roles",
            "CREATE TABLE skali.scoped_roles (
                user_id bigint NOT NULL REFERENCES skali.users (id),
                role text NOT NULL,
                scope_type text NOT NULL,
                scope_id text NOT NULL,
                UNIQUE (user_id, role, scope_type, scope_id)
            );",
        ),
        Migration::new(
            8,
            "create panel sections",
            "CREATE TABLE skali.sections (
                id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
                title text NOT NULL CHECK (title <> ''),
                position integer NOT NULL
            );
            ALTER TABLE skali.tile_settings ADD COLUMN section_id bigint
                REFERENCES skali.sections (id) ON DELETE SET NULL;",
        ),
        Migration::new(
            9,
            "create panel texts",
            "CREATE TABLE skali.panel (
                only_row boolean PRIMARY KEY DEFAULT true CHECK (only_row),
                name text,
                label text,
                heading text,
                description text,
                show_welcome boolean NOT NULL DEFAULT true
            );
            INSERT INTO skali.panel DEFAULT VALUES;",
        ),
        Migration::new(
            10,
            "let an account be anonymised",
            "ALTER TABLE skali.users
                ALTER COLUMN email DROP NOT NULL,
                ALTER COLUMN display_name DROP NOT NULL,
                ADD COLUMN deleted_at timestamptz,
                ADD CONSTRAINT users_deleted_has_no_email
                    CHECK (status <> 'deleted' OR email IS NULL);",
        ),
        Migration::new(
            11,
            "let a tile be granted to one user",
            "ALTER TABLE skali.tile_grants
                ADD COLUMN user_id bigint REFERENCES skali.users (id) ON DELETE CASCADE,
                DROP CONSTRAINT tile_grants_grantee_kind_check,
                ADD CONSTRAINT tile_grants_grantee_kind_check
                    CHECK (grantee_kind IN ('group', 'logged_in', 'public', 'user'));
            DROP INDEX skali.tile_grants_kind_unique;
            CREATE UNIQUE INDEX tile_grants_kind_unique
                ON skali.tile_grants (tile_id, grantee_kind)
                WHERE group_id IS NULL AND user_id IS NULL;
            CREATE UNIQUE INDEX tile_grants_user_unique
                ON skali.tile_grants (tile_id, user_id) WHERE user_id IS NOT NULL;",
        ),
        Migration::new(
            12,
            "create the theme",
            "CREATE TABLE skali.theme (
                only_row boolean PRIMARY KEY DEFAULT true CHECK (only_row),
                hero text,
                accent text,
                primary_colour text
            );
            INSERT INTO skali.theme DEFAULT VALUES;",
        ),
        Migration::new(
            13,
            "drop the stored panel layout",
            "ALTER TABLE skali.tile_settings
                DROP COLUMN section_id,
                DROP COLUMN visibility,
                DROP COLUMN position;
            DROP TABLE skali.sections;
            DROP TABLE skali.panel;",
        ),
        Migration::new(
            14,
            "create the uploaded images",
            "CREATE TABLE skali.images (
                kind text PRIMARY KEY CHECK (kind IN ('logo', 'background')),
                bytes bytea NOT NULL,
                content_type text NOT NULL,
                size integer NOT NULL,
                updated_at timestamptz NOT NULL DEFAULT now()
            );",
        ),
        Migration::new(
            15,
            "give the theme a background kind",
            "ALTER TABLE skali.theme ADD COLUMN background_kind text NOT NULL DEFAULT 'plain'
                CHECK (background_kind IN ('plain', 'image'));",
        ),
        Migration::new(
            16,
            "give the theme secondary and page colours",
            "ALTER TABLE skali.theme ADD COLUMN secondary text, ADD COLUMN page text;",
        ),
        Migration::new(
            17,
            "create the MCP settings",
            "CREATE TABLE skali.mcp_settings (
                one_row boolean PRIMARY KEY DEFAULT true CHECK (one_row),
                enabled boolean NOT NULL DEFAULT false,
                anonymous boolean NOT NULL DEFAULT false,
                server_name text,
                instructions text
            );
            INSERT INTO skali.mcp_settings DEFAULT VALUES;",
        ),
        Migration::new(
            18,
            "give the MCP settings a rate limit",
            "ALTER TABLE skali.mcp_settings ADD COLUMN requests_per_minute integer NOT NULL
                DEFAULT 60;",
        ),
        Migration::new(
            19,
            "create the general settings",
            // A NULL timezone is the default
            "CREATE TABLE skali.general_settings (
                one_row boolean PRIMARY KEY DEFAULT true CHECK (one_row),
                timezone text,
                updated_at timestamptz
            );
            INSERT INTO skali.general_settings DEFAULT VALUES;",
        ),
        Migration::new(
            20,
            "create the mail settings",
            // A NULL host is nothing stored
            "CREATE TABLE skali.mail_settings (
                one_row boolean PRIMARY KEY DEFAULT true CHECK (one_row),
                host text,
                port integer,
                tls text,
                login_user text,
                from_address text,
                from_name text,
                test_inbox boolean NOT NULL DEFAULT false,
                updated_at timestamptz
            );
            INSERT INTO skali.mail_settings DEFAULT VALUES;",
        ),
        Migration::new(
            21,
            "give the mail settings a password",
            // Encrypted with SKALI_SECRET_KEY (ADR 0033 §2); NULL is none
            "ALTER TABLE skali.mail_settings ADD COLUMN password bytea;",
        ),
        Migration::new(
            22,
            "add the language to the general settings",
            // NULL until an admin chooses (ADR 0032 §1)
            "ALTER TABLE skali.general_settings ADD COLUMN language text;",
        ),
        Migration::new(
            23,
            "let a user be registered without an address",
            // An account is without an address exactly when it is registered
            // or deleted (ADR 0037 §1)
            "ALTER TABLE skali.users
                DROP CONSTRAINT users_deleted_has_no_email,
                ADD CONSTRAINT users_without_an_address_are_registered_or_deleted
                    CHECK ((email IS NULL) = (status IN ('registered', 'deleted'))),
                ADD CONSTRAINT users_registered_is_named
                    CHECK (status <> 'registered' OR display_name IS NOT NULL),
                ADD CONSTRAINT users_registered_is_no_admin
                    CHECK (status <> 'registered' OR NOT is_admin);",
        ),
        Migration::new(
            24,
            "keep the colours from before the last change of the theme",
            // A NULL is nothing to bring back
            "ALTER TABLE skali.theme ADD COLUMN previous_colours jsonb;",
        ),
    ]
}

/// What a run applied: module id, version and description, in order.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Report {
    pub applied: Vec<(String, u32, String)>,
}

#[derive(Debug)]
pub enum MigrateError {
    /// The database refused a statement.
    Database {
        module: String,
        version: Option<u32>,
        source: sqlx::Error,
    },
    /// An applied migration's SQL differs from the build's.
    ChecksumMismatch { module: String, version: u32 },
    /// The history holds a version the build does not declare for the
    /// module: the database is newer than the build.
    UnknownVersion { module: String, version: u32 },
    /// A declared version is unapplied while a later one is applied.
    Gap { module: String, version: u32 },
    /// A tick was still running when the wait for it reached its limit.
    TickRunning { waited: Duration },
}

impl fmt::Display for MigrateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MigrateError::Database {
                module,
                version: Some(version),
                source,
            } => write!(f, "migration {version} of module {module} failed: {source}"),
            MigrateError::Database {
                module,
                version: None,
                source,
            } => write!(f, "migrating module {module} failed: {source}"),
            MigrateError::ChecksumMismatch { module, version } => write!(
                f,
                "migration {version} of module {module} was applied with different SQL than the build's"
            ),
            MigrateError::UnknownVersion { module, version } => write!(
                f,
                "migration {version} of module {module} is applied but the build does not declare it"
            ),
            MigrateError::Gap { module, version } => write!(
                f,
                "migration {version} of module {module} is unapplied while a later one is applied"
            ),
            MigrateError::TickRunning { waited } => write!(
                f,
                "a tick is running: waited {waited:?} for it to end, and changed nothing"
            ),
        }
    }
}

impl std::error::Error for MigrateError {}

/// Applies every pending migration of the platform and then of each
/// module, in the order given, on one connection.
///
/// A Postgres advisory lock held for the whole run lets only one run
/// at a time apply migrations. The run waits for the ticks that are
/// running, five minutes at most, and changes nothing before they have
/// ended.
pub async fn migrate(conn: &mut PgConnection, modules: &[Module]) -> Result<Report, MigrateError> {
    migrate_waiting(conn, modules, TICK_WAIT).await
}

/// [`migrate`], waiting for running ticks for `limit` at the most.
async fn migrate_waiting(
    conn: &mut PgConnection,
    modules: &[Module],
    limit: Duration,
) -> Result<Report, MigrateError> {
    let locked = |source| MigrateError::Database {
        module: PLATFORM.to_string(),
        version: None,
        source,
    };
    sqlx::query("SELECT pg_advisory_lock($1)")
        .bind(LOCK_KEY)
        .execute(&mut *conn)
        .await
        .map_err(locked)?;
    let result = migrate_without_ticks(conn, modules, limit).await;
    let unlocked = sqlx::query("SELECT pg_advisory_unlock($1)")
        .bind(LOCK_KEY)
        .execute(&mut *conn)
        .await;
    let report = result?;
    unlocked.map_err(locked)?;
    Ok(report)
}

/// Whether any migration of the platform or of a module is not applied
/// yet. A database that has drifted from the build is refused, as
/// `migrate` refuses it.
pub async fn pending(conn: &mut PgConnection, modules: &[Module]) -> Result<bool, MigrateError> {
    let platform = platform_migrations();
    let sets: Vec<(&str, &[Migration])> = std::iter::once((PLATFORM, platform.as_slice()))
        .chain(
            modules
                .iter()
                .map(|m| (m.id.as_str(), m.migrations.as_slice())),
        )
        .collect();
    for (module, migrations) in &sets {
        verify(conn, module, migrations).await?;
    }
    for (module, migrations) in &sets {
        let applied =
            applied_migrations(conn, module)
                .await
                .map_err(|source| MigrateError::Database {
                    module: module.to_string(),
                    version: None,
                    source,
                })?;
        if migrations
            .iter()
            .any(|m| applied.iter().all(|(version, _)| *version != m.version))
        {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Runs the migrations while no tick runs.
async fn migrate_without_ticks(
    conn: &mut PgConnection,
    modules: &[Module],
    limit: Duration,
) -> Result<Report, MigrateError> {
    let locked = |source| MigrateError::Database {
        module: PLATFORM.to_string(),
        version: None,
        source,
    };
    // Only this wait is limited: the migrations themselves are not
    sqlx::query("SELECT set_config('lock_timeout', $1, false)")
        .bind(format!("{}ms", limit.as_millis()))
        .execute(&mut *conn)
        .await
        .map_err(locked)?;
    sqlx::query("SELECT pg_advisory_lock($1)")
        .bind(TICK_LOCK_KEY)
        .execute(&mut *conn)
        .await
        .map_err(|source| {
            let code = source.as_database_error().and_then(|error| error.code());
            if code.as_deref() == Some(LOCK_NOT_AVAILABLE) {
                MigrateError::TickRunning { waited: limit }
            } else {
                locked(source)
            }
        })?;
    sqlx::query("RESET lock_timeout")
        .execute(&mut *conn)
        .await
        .map_err(locked)?;
    let result = migrate_locked(conn, modules).await;
    let unlocked = sqlx::query("SELECT pg_advisory_unlock($1)")
        .bind(TICK_LOCK_KEY)
        .execute(&mut *conn)
        .await;
    let report = result?;
    unlocked.map_err(locked)?;
    Ok(report)
}

async fn migrate_locked(
    conn: &mut PgConnection,
    modules: &[Module],
) -> Result<Report, MigrateError> {
    let mut report = Report::default();
    let platform = platform_migrations();
    verify(conn, PLATFORM, &platform).await?;
    for module in modules {
        verify(conn, &module.id, &module.migrations).await?;
    }
    apply(conn, PLATFORM, &platform, &mut report).await?;
    for module in modules {
        apply(conn, &module.id, &module.migrations, &mut report).await?;
    }
    Ok(report)
}

pub(crate) fn checksum(sql: &str) -> String {
    Sha256::digest(sql.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// The versions and checksums of a module already recorded in the
/// history. Before the platform's first migration there is no history
/// table, so nothing.
async fn applied_migrations(
    conn: &mut PgConnection,
    module: &str,
) -> Result<Vec<(u32, String)>, sqlx::Error> {
    let exists: bool =
        sqlx::query_scalar("SELECT to_regclass('skali.migration_history') IS NOT NULL")
            .fetch_one(&mut *conn)
            .await?;
    if !exists {
        return Ok(Vec::new());
    }
    let rows: Vec<(i32, String)> =
        sqlx::query_as("SELECT version, checksum FROM skali.migration_history WHERE module = $1")
            .bind(module)
            .fetch_all(&mut *conn)
            .await?;
    Ok(rows
        .into_iter()
        .map(|(version, checksum)| (version as u32, checksum))
        .collect())
}

/// Refuses a database that has drifted from the build, before anything
/// is applied.
async fn verify(
    conn: &mut PgConnection,
    module: &str,
    migrations: &[Migration],
) -> Result<(), MigrateError> {
    let applied =
        applied_migrations(conn, module)
            .await
            .map_err(|source| MigrateError::Database {
                module: module.to_string(),
                version: None,
                source,
            })?;
    for (version, recorded) in &applied {
        let Some(declared) = migrations.iter().find(|m| m.version == *version) else {
            return Err(MigrateError::UnknownVersion {
                module: module.to_string(),
                version: *version,
            });
        };
        if checksum(&declared.sql) != *recorded {
            return Err(MigrateError::ChecksumMismatch {
                module: module.to_string(),
                version: *version,
            });
        }
    }
    let latest = applied.iter().map(|(version, _)| *version).max();
    let skipped = migrations
        .iter()
        .map(|migration| migration.version)
        .filter(|version| Some(*version) < latest)
        .find(|version| applied.iter().all(|(applied, _)| applied != version));
    if let Some(version) = skipped {
        return Err(MigrateError::Gap {
            module: module.to_string(),
            version,
        });
    }
    Ok(())
}

async fn apply(
    conn: &mut PgConnection,
    module: &str,
    migrations: &[Migration],
    report: &mut Report,
) -> Result<(), MigrateError> {
    let fail = |version, source| MigrateError::Database {
        module: module.to_string(),
        version,
        source,
    };
    conn.execute(format!(r#"CREATE SCHEMA IF NOT EXISTS "{module}""#).as_str())
        .await
        .map_err(|e| fail(None, e))?;
    let applied: Vec<u32> = applied_migrations(conn, module)
        .await
        .map_err(|e| fail(None, e))?
        .into_iter()
        .map(|(version, _)| version)
        .collect();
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
        assert!(matches!(
            &error,
            MigrateError::Database { module, version: Some(2), .. } if module == "club"
        ));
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
        // the platform's migrations 1 to 24 and the club's migration 1
        assert_eq!(applied, 25);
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
            (
                "skali",
                2,
                "create users, credentials, one-time links and sessions",
            ),
            ("skali", 3, "create the login throttle counters"),
            ("skali", 4, "create the audit log"),
            ("skali", 5, "create groups and their members"),
            ("skali", 6, "create tile settings and tile grants"),
            ("skali", 7, "create scoped roles"),
            ("skali", 8, "create panel sections"),
            ("skali", 9, "create panel texts"),
            ("skali", 10, "let an account be anonymised"),
            ("skali", 11, "let a tile be granted to one user"),
            ("skali", 12, "create the theme"),
            ("skali", 13, "drop the stored panel layout"),
            ("skali", 14, "create the uploaded images"),
            ("skali", 15, "give the theme a background kind"),
            ("skali", 16, "give the theme secondary and page colours"),
            ("skali", 17, "create the MCP settings"),
            ("skali", 18, "give the MCP settings a rate limit"),
            ("skali", 19, "create the general settings"),
            ("skali", 20, "create the mail settings"),
            ("skali", 21, "give the mail settings a password"),
            ("skali", 22, "add the language to the general settings"),
            ("skali", 23, "let a user be registered without an address"),
            (
                "skali",
                24,
                "keep the colours from before the last change of the theme",
            ),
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
        assert_eq!(rows.len(), 25);
    }

    #[tokio::test]
    async fn describe_lists_the_checksums_that_a_run_records() {
        let db = TestDb::new().await;
        let mut conn = db.connect().await;
        let modules = [club()];
        migrate(&mut conn, &modules).await.unwrap();
        let recorded: Vec<(String, i32, String)> = sqlx::query_as(
            "SELECT module, version, checksum FROM skali.migration_history ORDER BY module, version",
        )
        .fetch_all(&mut conn)
        .await
        .unwrap();

        let build = crate::Build {
            variant: "demo",
            panel: b"",
            panel_file: "panel.json",
        };
        let panel = crate::panel_config::parse(br#"{"name": "Example Club", "tiles": []}"#, &[])
            .expect("a valid config");
        let json = serde_json::to_value(crate::describe(build, &modules, panel)).unwrap();
        let listed = |module: &str, migrations: &serde_json::Value| {
            migrations
                .as_array()
                .into_iter()
                .flatten()
                .map(|m| {
                    (
                        module.to_string(),
                        m["version"].as_i64().unwrap() as i32,
                        m["checksum"].as_str().unwrap_or_default().to_string(),
                    )
                })
                .collect::<Vec<_>>()
        };
        let mut described = listed("club", &json["modules"][0]["migrations"]);
        described.extend(listed("skali", &json["migrations"]));
        assert_eq!(described, recorded);
    }

    #[tokio::test]
    async fn at_the_limit_a_run_gives_up_says_that_a_tick_is_running_and_changes_nothing() {
        let db = TestDb::new().await;
        let mut tick = db.connect().await;
        assert!(lock_for_tick(&mut tick).await.unwrap());
        let mut conn = db.connect().await;
        let short = Duration::from_millis(200);
        let modules = [club()];
        let run = migrate_waiting(&mut conn, &modules, short);
        let error = tokio::time::timeout(Duration::from_secs(30), run)
            .await
            .expect("the run gives up at its limit")
            .unwrap_err()
            .to_string();
        let untouched = pending(&mut tick, &modules).await.unwrap();
        assert!(
            error.contains("a tick is running") && untouched,
            "{error}, untouched: {untouched}"
        );
    }

    fn club_with(sql: &str) -> Module {
        Module::new("club").migrations([Migration::new(1, "create teams", sql)])
    }

    #[tokio::test]
    async fn an_applied_migration_whose_sql_changed_is_refused_and_nothing_is_applied() {
        let db = TestDb::new().await;
        let mut conn = db.connect().await;
        migrate(&mut conn, &[club_with("CREATE TABLE team (id int);")])
            .await
            .unwrap();
        let edited = Module::new("club").migrations([
            Migration::new(1, "create teams", "CREATE TABLE team (id bigint);"),
            Migration::new(2, "create games", "CREATE TABLE game (id int);"),
        ]);
        let error = migrate(&mut conn, &[edited]).await.unwrap_err();
        assert!(matches!(
            &error,
            MigrateError::ChecksumMismatch { module, version: 1 } if module == "club"
        ));
        let tables: Vec<String> = sqlx::query_scalar(
            "SELECT table_name::text FROM information_schema.tables WHERE table_schema = 'club'",
        )
        .fetch_all(&mut conn)
        .await
        .unwrap();
        assert_eq!(tables, ["team"]);
    }

    #[tokio::test]
    async fn the_pending_check_refuses_an_applied_migration_whose_sql_changed() {
        let db = TestDb::new().await;
        let mut conn = db.connect().await;
        migrate(&mut conn, &[club_with("CREATE TABLE team (id int);")])
            .await
            .unwrap();
        let error = pending(&mut conn, &[club_with("CREATE TABLE team (id bigint);")])
            .await
            .unwrap_err();
        assert!(matches!(
            &error,
            MigrateError::ChecksumMismatch { module, version: 1 } if module == "club"
        ));
    }

    #[tokio::test]
    async fn an_applied_version_the_build_does_not_declare_is_refused() {
        let db = TestDb::new().await;
        let mut conn = db.connect().await;
        let newer = Module::new("club").migrations([
            Migration::new(1, "create teams", "CREATE TABLE team (id int);"),
            Migration::new(2, "create games", "CREATE TABLE game (id int);"),
        ]);
        migrate(&mut conn, &[newer]).await.unwrap();
        let older = Module::new("club").migrations([Migration::new(
            1,
            "create teams",
            "CREATE TABLE team (id int);",
        )]);
        let error = migrate(&mut conn, &[older]).await.unwrap_err();
        assert!(matches!(
            &error,
            MigrateError::UnknownVersion { module, version: 2 } if module == "club"
        ));
    }

    #[tokio::test]
    async fn a_gap_in_the_applied_versions_is_refused() {
        let db = TestDb::new().await;
        let mut conn = db.connect().await;
        let build = |versions: &[u32]| {
            Module::new("club").migrations(versions.iter().map(|version| {
                Migration::new(
                    *version,
                    "create a table",
                    format!("CREATE TABLE t{version} (id int);"),
                )
            }))
        };
        migrate(&mut conn, &[build(&[1, 3])]).await.unwrap();
        let error = migrate(&mut conn, &[build(&[1, 2, 3])]).await.unwrap_err();
        assert!(matches!(
            &error,
            MigrateError::Gap { module, version: 2 } if module == "club"
        ));
    }

    #[tokio::test]
    async fn a_tile_removed_from_the_build_keeps_its_schema_and_data() {
        let db = TestDb::new().await;
        let mut conn = db.connect().await;
        let shop = Module::new("shop").migrations([Migration::new(
            1,
            "create items",
            "CREATE TABLE item (name text); INSERT INTO item VALUES ('ball');",
        )]);
        migrate(&mut conn, &[club(), shop]).await.unwrap();
        assert!(migrate(&mut conn, &[club()]).await.is_ok());
        let items: Vec<String> = sqlx::query_scalar("SELECT name FROM shop.item")
            .fetch_all(&mut conn)
            .await
            .unwrap();
        assert_eq!(items, ["ball"]);
    }
}
