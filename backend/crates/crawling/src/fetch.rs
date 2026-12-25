//! The fetch of one address. It follows no redirect: where one leads has not
//! been checked against robots.txt or the module's own rules.

use std::time::Duration;

use reqwest::redirect::Policy;
use reqwest::{header, StatusCode};
use url::Url;

/// For one page, its body included.
const TIMEOUT: Duration = Duration::from_secs(30);

/// What [`fetch`] asks with. Only [`client`] makes one, so none follows
/// redirects.
pub struct Client(reqwest::Client);

/// A client that says it is `user_agent`.
pub fn client(user_agent: &str) -> Result<Client, String> {
    reqwest::Client::builder()
        .timeout(TIMEOUT)
        .redirect(Policy::none())
        .user_agent(user_agent)
        .build()
        .map(Client)
        .map_err(reason)
}

/// What the site answered for an address.
#[derive(Debug, PartialEq, Eq)]
pub enum Answer {
    Text(String),
    /// 404 or 410: there is no such page.
    Gone,
    /// The page is elsewhere: its `Location`.
    Moved(String),
}

/// The answer at `url`, or why there is none to use.
pub async fn fetch(client: &Client, url: &Url) -> Result<Answer, String> {
    let answer = client.0.get(url.clone()).send().await.map_err(reason)?;
    let status = answer.status();
    if matches!(status, StatusCode::NOT_FOUND | StatusCode::GONE) {
        return Ok(Answer::Gone);
    }
    if status.is_redirection() {
        let location = answer.headers().get(header::LOCATION);
        return location
            .and_then(|location| location.to_str().ok())
            .map(|location| Answer::Moved(location.to_string()))
            .ok_or_else(|| refused(status));
    }
    if !status.is_success() {
        return Err(refused(status));
    }
    answer.text().await.map(Answer::Text).map_err(reason)
}

fn refused(status: StatusCode) -> String {
    format!("the site answered {}", status.as_u16())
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

#[cfg(test)]
mod tests {
    use tokio::net::TcpListener;
    use tokio::time::{self, Instant};

    use super::*;

    #[test]
    fn a_page_that_does_not_come_is_given_up_on_after_30_seconds() {
        // One thread, so that the clock can be paused
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("a runtime");
        runtime.block_on(async {
            // Connections are taken by the system and never answered
            let silent = TcpListener::bind("127.0.0.1:0").await.expect("a port");
            let address = format!("http://{}/", silent.local_addr().expect("an address"));
            let url = Url::parse(&address).expect("a URL");
            let client = client("example-crawler/1").expect("a client");
            // The clock jumps to the next timer when there is nothing to do
            time::pause();
            let start = Instant::now();
            let got = time::timeout(Duration::from_secs(120), fetch(&client, &url)).await;
            assert_eq!(
                (got.ok(), start.elapsed().as_secs()),
                (
                    Some(Err("the site did not answer within 30 seconds".to_string())),
                    30
                )
            );
        });
    }
}
