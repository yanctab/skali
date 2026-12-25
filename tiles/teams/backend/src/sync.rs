//! The sync: reads the team list and stores its teams.

use skali_crawling::fetch::{self, Answer};
use skali_module_api::sqlx::PgPool;
use url::Url;

use crate::{list, repo};

/// Reads the team list and stores its teams.
pub async fn sync(db: &PgPool) -> Result<(), String> {
    let source = repo::load(db)
        .await
        .map_err(|_| "could not read the source")?
        .ok_or("set up the Svenskalag source first")?;
    let address = Url::parse(&source.address).map_err(|_| "the address is not valid")?;
    let client = fetch::client(&source.user_agent())?;
    let html = match fetch::fetch(&client, &address).await? {
        Answer::Text(html) => html,
        Answer::Gone => return Err("the site has no page at the address".to_string()),
        Answer::Moved(_) => return Err("the list is elsewhere".to_string()),
    };
    repo::store(db, &list::teams(&html, &address))
        .await
        .map_err(|_| "could not store the teams".to_string())
}
