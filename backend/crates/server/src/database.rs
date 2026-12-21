//! What the command line does with the database: connect to the one at
//! `SKALI_DATABASE_URL`, migrate it, or check that it is migrated.

use sqlx::{Connection, PgConnection};

/// Connects to the database at `url`, which is `SKALI_DATABASE_URL`.
pub async fn connect(url: Option<&str>) -> Result<PgConnection, String> {
    let url = url.ok_or("SKALI_DATABASE_URL is not set; it must be the URL of the Postgres")?;
    PgConnection::connect(url)
        .await
        .map_err(|error| format!("could not connect to the database at SKALI_DATABASE_URL: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn without_a_database_url_the_error_names_the_variable() {
        let error = connect(None).await.err().unwrap();
        assert!(error.contains("SKALI_DATABASE_URL"), "{error}");
    }
}
