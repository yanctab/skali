//! The module's own HTTP client. It follows no redirect: where one leads has
//! not been checked against robots.txt or the source.

use std::time::Duration;

use reqwest::redirect::Policy;
use reqwest::Client;
use url::Url;

/// For one page, its body included.
const TIMEOUT: Duration = Duration::from_secs(30);

/// A client that says it is `user_agent`.
pub fn client(user_agent: &str) -> Result<Client, String> {
    Client::builder()
        .timeout(TIMEOUT)
        .redirect(Policy::none())
        .user_agent(user_agent)
        .build()
        .map_err(reason)
}

/// The text at `url`, or why it cannot be had.
pub async fn fetch(client: &Client, url: &Url) -> Result<String, String> {
    let answer = client.get(url.clone()).send().await.map_err(reason)?;
    let status = answer.status();
    if !status.is_success() {
        return Err(format!("the site answered {}", status.as_u16()));
    }
    answer.text().await.map_err(reason)
}

fn reason(error: reqwest::Error) -> String {
    let reason = if error.is_timeout() {
        "the site did not answer within 30 seconds"
    } else if error.is_connect() {
        "could not connect to the site"
    } else if error.is_builder() {
        "the User-Agent cannot be sent"
    } else {
        "could not fetch from the site"
    };
    reason.to_string()
}
