//! Fetching the calendar of a source.

/// The calendar at `url`, or why it cannot be had.
pub async fn calendar(url: &str) -> Result<Vec<u8>, String> {
    let failed = |_| "could not fetch the calendar".to_string();
    let builder = reqwest::Client::builder();
    #[cfg(test)]
    let builder = tests::trusting_the_test_server(builder);
    let client = builder.build().map_err(failed)?;
    let answer = client.get(url).send().await.map_err(failed)?;
    Ok(answer.bytes().await.map_err(failed)?.to_vec())
}

#[cfg(test)]
pub(crate) mod tests;
