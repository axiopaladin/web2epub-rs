//! HTTP client using ghostwire for Cloudflare-bypassed fetching.

use ghostwire::Ghostwire;
use scraper::Html;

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
}
