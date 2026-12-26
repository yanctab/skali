//! The addresses the weekend post is mailed to.

use skali_module_api::serde::Serialize;
use skali_module_api::sqlx::{self, PgPool};

/// As many as one mail takes.
const MOST: i64 = 50;

#[derive(Debug, Serialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Recipient {
    pub id: i64,
    pub address: String,
}

/// Why an address was not added.
pub enum Refusal {
    Invalid,
    Taken,
    Full,
}

/// The recipients, in the order they were added.
pub async fn list(db: &PgPool) -> Result<Vec<Recipient>, sqlx::Error> {
    let rows: Vec<(i64, String)> =
        sqlx::query_as("SELECT id, address FROM calendar.post_mail_recipient ORDER BY id")
            .fetch_all(db)
            .await?;
    Ok(rows
        .into_iter()
        .map(|(id, address)| Recipient { id, address })
        .collect())
}

/// Adds the address, without the spaces around it.
pub async fn add(db: &PgPool, address: &str) -> Result<Result<Recipient, Refusal>, sqlx::Error> {
    let address = address.trim();
    if !well_formed(address) {
        return Ok(Err(Refusal::Invalid));
    }
    let mut transaction = db.begin().await?;
    // One add at a time, so that two cannot both take the last place
    sqlx::query("LOCK TABLE calendar.post_mail_recipient IN SHARE ROW EXCLUSIVE MODE")
        .execute(&mut *transaction)
        .await?;
    let (taken, count): (bool, i64) = sqlx::query_as(
        "SELECT COALESCE(bool_or(lower(address) = lower($1)), false), count(*)
         FROM calendar.post_mail_recipient",
    )
    .bind(address)
    .fetch_one(&mut *transaction)
    .await?;
    if taken {
        return Ok(Err(Refusal::Taken));
    }
    if count >= MOST {
        return Ok(Err(Refusal::Full));
    }
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO calendar.post_mail_recipient (address) VALUES ($1) RETURNING id",
    )
    .bind(address)
    .fetch_one(&mut *transaction)
    .await?;
    transaction.commit().await?;
    Ok(Ok(Recipient {
        id,
        address: address.to_string(),
    }))
}

/// Removes the recipient; whether there was one.
pub async fn remove(db: &PgPool, id: i64) -> Result<bool, sqlx::Error> {
    let removed = sqlx::query("DELETE FROM calendar.post_mail_recipient WHERE id = $1")
        .bind(id)
        .execute(db)
        .await?;
    Ok(removed.rows_affected() > 0)
}

/// Whether this is one bare address, `name@domain`: no display name, no list
/// and no quoting. It is the rule by which skali's mail sender refuses a
/// whole mail, so no address that it would refuse is kept.
fn well_formed(address: &str) -> bool {
    let Some((name, domain)) = address.split_once('@') else {
        return false;
    };
    let plain = |c: char| !(c.is_whitespace() || c.is_control() || "()<>[]:;@\\,\"".contains(c));
    let label = |label: &str| {
        !label.is_empty()
            && !label.starts_with('-')
            && !label.ends_with('-')
            && label.chars().all(|c| c.is_alphanumeric() || c == '-')
    };
    name.split('.')
        .all(|part| !part.is_empty() && part.chars().all(plain))
        && domain.split('.').all(label)
}
