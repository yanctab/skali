//! What the command line does with the database: connect to the one at
//! `SKALI_DATABASE_URL`, migrate it, or check that it is migrated.

use crate::migrate::{migrate, pending};
use skali_module_api::Module;
use sqlx::{Connection, PgConnection};

/// Connects to the database at `url`, which is `SKALI_DATABASE_URL`.
pub async fn connect(url: Option<&str>) -> Result<PgConnection, String> {
    let url = url.ok_or("SKALI_DATABASE_URL is not set; it must be the URL of the Postgres")?;
    PgConnection::connect(url).await.map_err(|error| {
        format!("could not connect to the database at SKALI_DATABASE_URL: {error}")
    })
}

/// A pool of connections to the database at `url`, for the program that serves.
pub async fn pool(url: Option<&str>) -> Result<sqlx::PgPool, String> {
    let url = url.ok_or("SKALI_DATABASE_URL is not set; it must be the URL of the Postgres")?;
    sqlx::PgPool::connect(url).await.map_err(|error| {
        format!("could not connect to the database at SKALI_DATABASE_URL: {error}")
    })
}

/// `skali migrate`: applies the pending migrations of the platform and
/// of every module, and logs what it applied per module.
pub async fn migrate_command(url: Option<&str>, modules: &[Module]) -> Result<(), String> {
    let mut conn = connect(url).await?;
    let report = migrate(&mut conn, modules)
        .await
        .map_err(|error| error.to_string())?;
    for (module, version, description) in &report.applied {
        tracing::info!(%module, version, %description, "applied migration");
    }
    if report.applied.is_empty() {
        tracing::info!("no pending migrations");
    }
    Ok(())
}

/// What `skali serve` checks before it binds: the database is reachable
/// and has no pending migrations. It never migrates by itself.
pub async fn ensure_migrated(url: Option<&str>, modules: &[Module]) -> Result<(), String> {
    let mut conn = connect(url).await?;
    let pending = pending(&mut conn, modules)
        .await
        .map_err(|error| error.to_string())?;
    if pending {
        return Err("the database has pending migrations; run `skali migrate` first".to_string());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testdb::TestDb;

    const UNREACHABLE: &str = "postgres://nobody@127.0.0.1:1/none";

    #[tokio::test]
    async fn migrating_an_unreachable_database_is_a_clear_error() {
        let error = migrate_command(Some(UNREACHABLE), &[]).await.unwrap_err();
        assert!(error.contains("could not connect"), "{error}");
    }

    #[tokio::test]
    async fn serving_without_a_database_url_names_the_variable() {
        let error = ensure_migrated(None, &[]).await.unwrap_err();
        assert!(error.contains("SKALI_DATABASE_URL"), "{error}");
    }

    #[tokio::test]
    async fn serving_is_refused_while_migrations_are_pending() {
        let db = TestDb::new().await;
        let error = ensure_migrated(Some(&db.url()), &[]).await.unwrap_err();
        assert!(error.contains("skali migrate"), "{error}");
    }

    #[tokio::test]
    async fn serving_is_allowed_once_migrated() {
        let db = TestDb::new().await;
        migrate_command(Some(&db.url()), &[]).await.unwrap();
        assert!(ensure_migrated(Some(&db.url()), &[]).await.is_ok());
    }

    #[tokio::test]
    async fn without_a_database_url_the_error_names_the_variable() {
        let error = connect(None).await.err().unwrap();
        assert!(error.contains("SKALI_DATABASE_URL"), "{error}");
    }
}
