//! Fetching the calendar of a source.

/// The calendar at `url`, or why it cannot be had. The reason is a fixed
/// text: the address can carry a private key, and reqwest's errors hold it.
pub async fn calendar(url: &str) -> Result<Vec<u8>, String> {
    let builder = reqwest::Client::builder();
    #[cfg(test)]
    let builder = tests::trusting_the_test_server(builder);
    let client = builder.build().map_err(reason)?;
    let answer = client.get(url).send().await.map_err(reason)?;
    Ok(answer.bytes().await.map_err(reason)?.to_vec())
}

fn reason(error: reqwest::Error) -> String {
    let reason = if error.is_connect() {
        "could not connect to the calendar server"
    } else {
        "could not fetch the calendar"
    };
    reason.to_string()
}

#[cfg(test)]
pub(crate) mod tests;
