//! HTTP client with retry logic mimicking WebToEpub's HttpClient.

use reqwest::Client;
use scraper::Html;
use std::time::Duration;

/// Retry policy derived from HTTP status code.
#[derive(Debug, Clone)]
pub struct RetryPolicy {
    pub delays: Vec<i32>, // seconds between retries
    pub prompt_user: bool,
    pub status: i32,
}

fn retry_policy_for_status(status: i32) -> RetryPolicy {
    let delays = vec![120, 60, 30, 15];
    match status {
        403 => RetryPolicy {
            delays: vec![1],
            prompt_user: true,
            status,
        },
        429 => RetryPolicy {
            delays,
            prompt_user: true,
            status,
        },
        445 => RetryPolicy {
            delays,
            prompt_user: false,
            status,
        },
        509 => RetryPolicy {
            delays,
            prompt_user: true,
            status,
        },
        500 => RetryPolicy {
            delays,
            prompt_user: false,
            status,
        },
        502 | 503 | 504 | 520 | 522 => RetryPolicy {
            delays,
            prompt_user: true,
            status,
        },
        524 => RetryPolicy {
            delays: vec![1],
            prompt_user: true,
            status,
        },
        999 => RetryPolicy {
            delays,
            prompt_user: false,
            status,
        },
        _ => RetryPolicy {
            delays: vec![],
            prompt_user: false,
            status,
        },
    }
}

/// HTTP client wrapping reqwest with retry logic.
#[derive(Debug, Clone)]
pub struct HttpClient {
    client: Client,
}

impl HttpClient {
    pub fn new() -> HttpClient {
        HttpClient {
            client: Client::builder()
                .timeout(Duration::from_secs(30))
                .user_agent("Mozilla/13.0 (WebToEpub; Rust)")
                .build()
                .unwrap(),
        }
    }

    /// Fetch text from URL with status-code retry logic.
    pub async fn fetch_text(&self, url: &str) -> Result<String, String> {
        self.fetch_text_with_retries(url, retry_policy_for_status(0))
            .await
    }

    async fn fetch_text_with_retries(
        &self,
        url: &str,
        _policy: RetryPolicy,
    ) -> Result<String, String> {
        let mut attempt = 0;
        loop {
            match self.client.get(url).send().await {
                Ok(resp) => {
                    if !resp.status().is_success() {
                        let status = resp.status().as_u16() as i32;
                        let new_policy = retry_policy_for_status(status);
                        if new_policy.delays.is_empty() {
                            return Err(format!("HTTP {} for {}", status, url));
                        }
                        if attempt < new_policy.delays.len() {
                            let delay = Duration::from_secs(new_policy.delays[attempt] as u64);
                            tokio::time::sleep(delay).await;
                            attempt += 1;
                            continue;
                        }
                        return Err(format!("HTTP {} for {} after retries", status, url));
                    }
                    return resp.text().await.map_err(|e| e.to_string());
                }
                Err(e) => {
                    return Err(format!("Fetch error for {}: {}", url, e));
                }
            }
        }
    }

    /// Fetch and parse as HTML document.
    pub async fn fetch_html(&self, url: &str) -> Result<Html, String> {
        let text = self.fetch_text(url).await?;
        Ok(Html::parse_document(&text))
    }
}
