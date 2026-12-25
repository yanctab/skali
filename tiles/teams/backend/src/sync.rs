//! The sync: reads the team list and stores its teams.

use skali_crawling::fetch::{self, Answer};
use skali_module_api::sqlx::PgPool;
use url::Url;

use crate::changes::{self, Changes};
use crate::{list, repo};

/// Reads the team list and stores its teams; a dry run only tells what that
/// would change.
pub async fn sync(db: &PgPool, dry_run: bool) -> Result<Changes, String> {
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
    let listed = list::teams(&html, &address);
    // A changed page layout must not look like a club without teams
    if listed.is_empty() {
        return Err("there are no teams on the list".to_string());
    }
    let stored = repo::crawled(db)
        .await
        .map_err(|_| "could not read the teams")?;
    let changes = changes::between(&listed, &stored);
    if !dry_run {
        repo::store(db, &listed)
            .await
            .map_err(|_| "could not store the teams")?;
    }
    Ok(changes)
}
