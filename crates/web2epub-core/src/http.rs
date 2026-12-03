//! HTTP client using ghostwire for Cloudflare-bypassed fetching.

use ghostwire::{Ghostwire, RequestOptions};
use reqwest::{
    Method,
    header::{HeaderMap, HeaderValue},
};
use scraper::Html;
use std::time::Duration;
use tokio::time::sleep;

/// HTTP client wrapping ghostwire, automatically handling CloudFlare challenges
pub struct HttpClient {
    ghostwire: Ghostwire,
}

impl HttpClient {
    pub fn new() -> HttpClient {
        HttpClient {
            ghostwire: Ghostwire::new().unwrap(),
        }
    }

    /// Fetch binary image data and its MIME type from URL.
    pub async fn fetch_image(&mut self, url: &str) -> Result<(Vec<u8>, String), String> {
        let mut headers = HeaderMap::new();
        headers.insert(
            "Accept",
            HeaderValue::from_static("image/jpeg,image/png;q=0.9"),
        );
        let resp_res = self
            .ghostwire
            .request(
                Method::GET,
                url,
                RequestOptions {
                    headers: Some(headers),
                    ..Default::default()
                },
            )
            .await;
        if resp_res.is_err() {
            let err = resp_res
                .err()
                .map(|e| e.to_string())
                .unwrap_or_else(|| "unknown error".to_string());
            return Err(format!("Fetch error for {}: {}", url, err));
        }
        let resp = resp_res.ok().unwrap();
        if !resp.status().is_success() {
            let status = resp.status().as_u16();
            return Err(format!("HTTP {} for {}", status, url));
        }
        let mime = resp
            .headers()
            .get("content-type")
            .and_then(|h| h.to_str().ok())
            .map(|s| s.to_string())
            .unwrap_or_else(|| "image/jpeg".to_string());
        let bytes_res = resp.bytes().await;
        let bytes: Vec<u8> = match bytes_res {
            Ok(b) => b.to_vec(),
            Err(e) => return Err(e.to_string()),
        };
        return Ok((bytes, mime));
    }

    /// Fetch text from URL
    pub async fn fetch_text(&mut self, url: &str) -> Result<String, String> {
        let resp_res = self.ghostwire.get(url).await;
        if resp_res.is_err() {
            let err = resp_res
                .err()
                .map(|e| e.to_string())
                .unwrap_or_else(|| "unknown error".to_string());
            return Err(format!("Fetch error for {}: {}", url, err));
        }
        let resp = resp_res.ok().unwrap();
        if !resp.status().is_success() {
            let status = resp.status().as_u16();
            return Err(format!("HTTP {} for {}", status, url));
        }
        resp.text().await.map_err(|e| e.to_string())
    }

    /// Fetch and parse as HTML document.
    pub async fn fetch_html(&mut self, url: &str) -> Result<Html, String> {
        let text = self.fetch_text(url).await?;
        Ok(Html::parse_document(&text))
    }

    /// Fetch text with retry on transient errors (429, 5xx).
    /// Retries up to `max_retries` times with exponential backoff starting at `initial_delay_ms`.
    pub async fn fetch_text_retry(
        &mut self,
        url: &str,
        max_retries: usize,
        initial_delay_ms: u64,
    ) -> Result<String, String> {
        let mut attempt = 0;
        let mut delay_ms = initial_delay_ms;
        loop {
            let resp_res = self.ghostwire.get(url).await;
            if resp_res.is_err() {
                if attempt >= max_retries {
                    let err = resp_res
                        .err()
                        .map(|e| e.to_string())
                        .unwrap_or_else(|| "unknown error".to_string());
                    return Err(format!(
                        "Fetch error for {}: {} (after {} retries)",
                        url, err, attempt
                    ));
                }
                sleep(Duration::from_millis(delay_ms)).await;
                delay_ms *= 2;
                attempt += 1;
                continue;
            }
            let resp = resp_res.ok().unwrap();
            let status = resp.status().as_u16();
            if !resp.status().is_success() && (status == 429 || status >= 500) {
                if attempt >= max_retries {
                    return Err(format!(
                        "HTTP {} for {} (after {} retries)",
                        status, url, attempt
                    ));
                }
                // TODO: check 429 responses for a recommended retry-after time
                sleep(Duration::from_millis(delay_ms)).await;
                delay_ms *= 2;
                attempt += 1;
                continue;
            }
            if !resp.status().is_success() {
                return Err(format!("HTTP {} for {}", status, url));
            }
            return resp.text().await.map_err(|e| e.to_string());
        }
    }
}
