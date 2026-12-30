use std::time::Duration;

use anyhow::anyhow;
use reqwest::blocking::{Client, Response};
use reqwest::header::AUTHORIZATION;

pub struct Fetcher {
    client: Client,
}

impl Fetcher {
    pub fn new() -> Self {
        Self {
            client: Client::builder()
                .connect_timeout(Duration::from_secs(10))
                .timeout(Duration::from_secs(30))
                .user_agent("gitcraft-fetcher")
                .build()
                .unwrap(),
        }
    }

    /// Fetch raw content from a URL with retry logic
    pub fn fetch_content(&self, url: &str) -> anyhow::Result<String> {
        self.get(url)?
            .text()
            .map_err(|e| anyhow!("The download from {} was cut off. Try again. ({})", url, e))
    }

    /// Fetch and parse JSON from a URL with retry logic
    pub fn fetch_json(&self, url: &str) -> anyhow::Result<serde_json::Value> {
        self.get(url)?
            .json()
            .map_err(|e| anyhow!("Unreadable answer from {}. Try again. ({})", url, e))
    }

    /// GET with up to 3 attempts, turning failures into advice
    fn get(&self, url: &str) -> anyhow::Result<Response> {
        let mut attempts = 0;
        let response = loop {
            let mut request = self.client.get(url);
            // The token is only ever sent to GitHub's API
            if url.starts_with("https://api.github.com/") {
                if let Ok(token) = std::env::var("GITHUB_TOKEN") {
                    request = request.header(AUTHORIZATION, format!("Bearer {}", token));
                }
            }
            match request.send() {
                Ok(response) if !response.status().is_server_error() => break response,
                Ok(response) if attempts >= 2 => break response,
                Ok(_) => {}
                Err(e) if attempts >= 2 => {
                    return Err(anyhow!(
                        "Could not reach {}. Check your internet connection and try again. ({})",
                        url,
                        e.without_url()
                    ));
                }
                Err(_) => {}
            }
            attempts += 1;
            std::thread::sleep(Duration::from_millis(100 * 2_u64.pow(attempts - 1)));
        };

        let status = response.status();
        if status.is_success() {
            return Ok(response);
        }
        let limited = status.as_u16() == 429
            || response
                .headers()
                .get("x-ratelimit-remaining")
                .is_some_and(|v| v == "0");
        Err(match status.as_u16() {
            _ if limited => anyhow!(
                "GitHub is limiting requests from your network (60 an hour without a token). Wait a while, or set GITHUB_TOKEN. ({})",
                url
            ),
            404 => anyhow!("404 Not Found: {}", url),
            code if code >= 500 => anyhow!(
                "The server is having trouble (HTTP {}). Try again shortly. ({})",
                code,
                url
            ),
            code => anyhow!("Failed to fetch from {}: HTTP {}", url, code),
        })
    }
}
