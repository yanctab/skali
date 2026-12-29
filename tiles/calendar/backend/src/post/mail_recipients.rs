//! The two lists of addresses of the weekly mail: who gets the post, and who
//! is told when it is held. Both have the same rules.

use skali_module_api::serde::Serialize;
use skali_module_api::sqlx::{self, PgPool};
use skali_module_api::well_formed_address;

/// As many as one mail takes.
const MOST: i64 = 50;

/// The most bytes of an address that mail can carry.
const LONGEST: usize = 254;

/// Whether mail can be sent to the address from outside: skali's mail sender
/// takes a domain without a dot, which a mistyped address often has.
fn reachable(address: &str) -> bool {
    let dotted = address
        .split_once('@')
        .is_some_and(|(_, domain)| domain.contains('.'));
    well_formed_address(address) && address.len() <= LONGEST && dotted
}

#[derive(Debug, Serialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Recipient {
    pub id: i64,
    pub address: String,
}

#[derive(Clone, Copy)]
pub enum List {
    /// Those the post is mailed to.
    Recipients,
    /// Those told when the weekly mail is held.
    Held,
}

impl List {
    fn table(self) -> &'static str {
        match self {
            List::Recipients => "calendar.post_mail_recipient",
            List::Held => "calendar.post_mail_held",
        }
    }
}

/// Why an address was not added.
pub enum Refusal {
    Invalid,
    Taken,
    Full,
}

/// The addresses of the list, in the order they were added.
pub async fn list(db: &PgPool, of: List) -> Result<Vec<Recipient>, sqlx::Error> {
    let query = format!("SELECT id, address FROM {} ORDER BY id", of.table());
    let rows: Vec<(i64, String)> = sqlx::query_as(&query).fetch_all(db).await?;
    Ok(rows
        .into_iter()
        .map(|(id, address)| Recipient { id, address })
        .collect())
}

/// Adds the address, without the spaces around it.
pub async fn add(
    db: &PgPool,
    to: List,
    address: &str,
) -> Result<Result<Recipient, Refusal>, sqlx::Error> {
    let address = address.trim();
    if !reachable(address) {
        return Ok(Err(Refusal::Invalid));
    }
    let mut transaction = db.begin().await?;
    // One add at a time, so that two cannot both take the last place
    let table = to.table();
    sqlx::query(&format!("LOCK TABLE {table} IN SHARE ROW EXCLUSIVE MODE"))
        .execute(&mut *transaction)
        .await?;
    let (taken, count): (bool, i64) = sqlx::query_as(&format!(
        "SELECT COALESCE(bool_or(lower(address) = lower($1)), false), count(*) FROM {table}"
    ))
    .bind(address)
    .fetch_one(&mut *transaction)
    .await?;
    if taken {
        return Ok(Err(Refusal::Taken));
    }
    if count >= MOST {
        return Ok(Err(Refusal::Full));
    }
    let id: i64 = sqlx::query_scalar(&format!(
        "INSERT INTO {table} (address) VALUES ($1) RETURNING id"
    ))
    .bind(address)
    .fetch_one(&mut *transaction)
    .await?;
    transaction.commit().await?;
    Ok(Ok(Recipient {
        id,
        address: address.to_string(),
    }))
}

/// Removes the address from the list; whether there was one.
pub async fn remove(db: &PgPool, from: List, id: i64) -> Result<bool, sqlx::Error> {
    let query = format!("DELETE FROM {} WHERE id = $1", from.table());
    let removed = sqlx::query(&query).bind(id).execute(db).await?;
    Ok(removed.rows_affected() > 0)
}
