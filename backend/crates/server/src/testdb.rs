//! A fresh, uniquely named database per test, on the Postgres at
//! `SKALI_DATABASE_URL`. The database is dropped with the `TestDb`.

use std::str::FromStr;
use std::sync::atomic::{AtomicU32, Ordering};

use sqlx::postgres::{PgConnectOptions, PgPoolOptions};
use sqlx::{Connection, Executor, PgConnection, PgPool};

/// Kept small: the tests run side by side, and so may several test runs,
/// on one Postgres with a limit on its connections.
const POOL_CONNECTIONS: u32 = 5;

static COUNTER: AtomicU32 = AtomicU32::new(0);

pub struct TestDb {
    name: String,
    admin: PgConnectOptions,
    #[cfg(test)]
    options: PgConnectOptions,
    url: String,
}

impl TestDb {
    pub async fn new() -> TestDb {
        let url = std::env::var("SKALI_DATABASE_URL")
            .expect("SKALI_DATABASE_URL must point at a running Postgres (run `just db-up`)");
        let admin = PgConnectOptions::from_str(&url).expect("SKALI_DATABASE_URL is a Postgres URL");
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock is after 1970")
            .as_nanos();
        let name = format!(
            "skali_test_{}_{}_{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed),
            nanos
        );
        let mut conn = PgConnection::connect_with(&admin)
            .await
            .expect("could not connect to the Postgres at SKALI_DATABASE_URL");
        conn.execute(format!(r#"CREATE DATABASE "{name}""#).as_str())
            .await
            .expect("could not create the test database");
        #[cfg(test)]
        let options = admin.clone().database(&name);
        let (base, query) = url.split_once('?').unwrap_or((&url, ""));
        let base = &base[..base.rfind('/').expect("the URL names a database")];
        let url = match query {
            "" => format!("{base}/{name}"),
            query => format!("{base}/{name}?{query}"),
        };
        TestDb {
            url,
            name,
            admin,
            #[cfg(test)]
            options,
        }
    }

    /// The URL of the test database.
    pub fn url(&self) -> String {
        self.url.clone()
    }

    /// A small pool of connections to the test database.
    pub async fn pool(&self) -> PgPool {
        PgPoolOptions::new()
            .max_connections(POOL_CONNECTIONS)
            .connect(&self.url)
            .await
            .expect("could not connect to the test database")
    }

    /// A new connection to the test database.
    #[cfg(test)]
    pub async fn connect(&self) -> PgConnection {
        PgConnection::connect_with(&self.options)
            .await
            .expect("could not connect to the test database")
    }
}

impl Drop for TestDb {
    fn drop(&mut self) {
        let admin = self.admin.clone();
        let name = self.name.clone();
        // Drop is not async: finish the cleanup on a thread of its own.
        let _ = std::thread::spawn(move || {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .expect("runtime");
            runtime.block_on(async {
                if let Ok(mut conn) = PgConnection::connect_with(&admin).await {
                    let _ = conn
                        .execute(
                            format!(r#"DROP DATABASE IF EXISTS "{name}" WITH (FORCE)"#).as_str(),
                        )
                        .await;
                }
            });
        })
        .join();
    }
}
