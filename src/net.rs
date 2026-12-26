//! Shared HTTP helpers.

use std::time::Duration;

use reqwest::blocking::Client;
use serde::de::DeserializeOwned;

use crate::config;
use crate::errors::QuestError;

/// Build a blocking HTTP client with the given timeout in seconds.
pub fn build_client(timeout_secs: u64) -> Result<Client, QuestError> {
    Client::builder()
        .timeout(Duration::from_secs(timeout_secs))
        .build()
        .map_err(|e| QuestError::Network(format!("Failed to build HTTP client: {e}")))
}

/// GET `url` and deserialize the response body as JSON.
pub fn fetch_json<T: DeserializeOwned>(
    url: &str,
    headers: &[(&str, &str)],
    params: &[(&str, &str)],
    timeout_secs: Option<u64>,
) -> Result<T, QuestError> {
    let client = build_client(timeout_secs.unwrap_or(config::REQUEST_TIMEOUT_SECS))?;
    let mut req = client.get(url);

    for (key, value) in headers {
        req = req.header(*key, *value);
    }
    if !params.is_empty() {
        req = req.query(params);
    }

    let resp = req
        .send()
        .map_err(|e| QuestError::Network(format!("Request to {url} failed: {e}")))?;

    let status = resp.status();
    if !status.is_success() {
        return Err(QuestError::Network(format!(
            "Request to {url} returned HTTP {status}"
        )));
    }

    resp.json::<T>()
        .map_err(|e| QuestError::Network(format!("Failed to parse JSON from {url}: {e}")))
}
