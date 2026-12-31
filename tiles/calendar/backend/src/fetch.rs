//! Fetching the calendar of a source: https only, with a time limit and a
//! size limit.
//!
//! The address can carry a private key, so why a fetch failed is one of the
//! fixed reasons of [`Why`]: reqwest's own errors hold the address. For the
//! same reason no `Referer` is sent on a redirect.

use std::time::Duration;

use reqwest::redirect::Policy;

use crate::why::Why;

/// For the connection, the TLS handshake included. reqwest gives up on a
/// connection that nobody answers after this long whatever [`TIMEOUT`] says.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(30);
/// For the whole fetch, the body included.
const TIMEOUT: Duration = Duration::from_secs(60);
/// The largest calendar that is read.
const MAX_BYTES: usize = 20 * 1024 * 1024;
const MAX_REDIRECTS: usize = 5;

/// The calendar at `url`, or why it cannot be had.
pub async fn calendar(url: &str) -> Result<Vec<u8>, Why> {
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
        return Err(Why::ServerAnswered {
            status: status.as_u16(),
        });
    }
    // Counted as it is read: an answer need not say its length, or say it right
    let mut body = Vec::new();
    while let Some(chunk) = answer.chunk().await.map_err(reason)? {
        if body.len() + chunk.len() > MAX_BYTES {
            return Err(Why::TooLarge {
                megabytes: MAX_BYTES / (1024 * 1024),
            });
        }
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}

fn reason(error: reqwest::Error) -> Why {
    if error.is_connect() && error.is_timeout() {
        Why::ConnectTimedOut
    } else if error.is_timeout() {
        Why::TimedOut
    } else if error.is_redirect() {
        Why::Redirected
    } else if error.is_builder() {
        Why::AddressNotHttps
    } else if error.is_connect() {
        Why::Unreachable
    } else {
        Why::NotFetched
    }
}

#[cfg(test)]
pub(crate) mod tests;
