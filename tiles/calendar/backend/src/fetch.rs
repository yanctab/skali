//! Fetching the calendar of a source: https only, with a time limit and a
//! size limit.
//!
//! The address can carry a private key, so why a fetch failed is told in
//! fixed texts: reqwest's own errors hold the address. For the same reason
//! no `Referer` is sent on a redirect.

use std::time::Duration;

use reqwest::redirect::Policy;

/// For the connection, the TLS handshake included. reqwest gives up on a
/// connection that nobody answers after this long whatever [`TIMEOUT`] says.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(30);
/// For the whole fetch, the body included.
const TIMEOUT: Duration = Duration::from_secs(60);
/// The largest calendar that is read.
const MAX_BYTES: usize = 20 * 1024 * 1024;
const MAX_REDIRECTS: usize = 5;

/// The calendar at `url`, or why it cannot be had.
pub async fn calendar(url: &str) -> Result<Vec<u8>, String> {
    let builder = reqwest::Client::builder()
        .https_only(true)
        .connect_timeout(CONNECT_TIMEOUT)
        .timeout(TIMEOUT)
        .redirect(Policy::limited(MAX_REDIRECTS))
        .referer(false)
        // Nothing is asked for compressed, and nothing is unpacked
        .no_gzip()
        .user_agent(concat!("skali-calendar/", env!("CARGO_PKG_VERSION")));
    #[cfg(test)]
    let builder = tests::trusting_the_test_server(builder);
    let client = builder.build().map_err(reason)?;
    let mut answer = client.get(url).send().await.map_err(reason)?;
    let status = answer.status();
    if !status.is_success() {
        return Err(format!("the calendar server answered {}", status.as_u16()));
    }
    // Counted as it is read: an answer need not say its length, or say it right
    let mut body = Vec::new();
    while let Some(chunk) = answer.chunk().await.map_err(reason)? {
        if body.len() + chunk.len() > MAX_BYTES {
            let cap = MAX_BYTES / (1024 * 1024);
            return Err(format!("the calendar is larger than {cap} MB"));
        }
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}

fn reason(error: reqwest::Error) -> String {
    let reason = if error.is_connect() && error.is_timeout() {
        "could not connect to the calendar server within 30 seconds"
    } else if error.is_timeout() {
        "the calendar server did not answer within 60 seconds"
    } else if error.is_redirect() {
        "the calendar address redirects to one that is not https, or more than 5 times"
    } else if error.is_builder() {
        "the calendar address is not an https address"
    } else if error.is_connect() {
        "could not connect to the calendar server"
    } else {
        "could not fetch the calendar"
    };
    reason.to_string()
}

#[cfg(test)]
pub(crate) mod tests;
