//! FanFiction.net provider implementation.

use regex::Regex;
use scraper::{Html, Selector};
use web2epub_core::{ChapterUrl, EpubMetaInfo, WebParser};

/// FanficNetParser: handles fanfiction.net stories.
#[derive(Debug, Clone, Default)]
pub struct FanficNetParser {}

impl WebParser for FanficNetParser {
    fn supported_hosts(&self) -> Vec<String> {
        return vec![String::from("fanfiction.net")];
    }

    /// Parse chapter list from story page select#chap_select (desktop) or
    /// select#jump (mobile). Option values are chapter indices like "1", "2".
    fn get_chapter_urls(&self, html: &str, base_url: &str) -> Result<Vec<ChapterUrl>, String> {
        // Extract story_id from base_url like "https://www.fanfiction.net/s/123/4"
        let re = Regex::new(r"/s/(\d+)/").unwrap();
        let find_id: Option<&str> = re.find(base_url).map(|m| m.as_str());
        let story_id: String = match find_id {
            Some(id) => id.to_string(),
            None => return Err(format!("Could not extract story ID from URL: {}", base_url)),
        };

        // Extract chapter title + number from HTML dropdown menu
        let doc = Html::parse_document(html);
        let sel = Selector::parse("select#chap_select, select#jump").unwrap();
        let opt_sel = Selector::parse("option").unwrap();
        let re_title = Regex::new(r"^\d+\s[\.]\s*(.*)").unwrap(); // FFN formats as `N. Title`
        let mut chapters: Vec<ChapterUrl> = Vec::new();
        for node in doc.select(&sel) {
            let mut count = 0;
            for opt in node.select(&opt_sel) {
                // Get chapter num from selector option value
                let ch_num = match opt.attr("value").map(|v| v.trim()) {
                    Some(num) if !num.is_empty() => num,
                    _ => continue, // Not the selector object we want
                };
                let source_url = format!("https://www.fanfiction.net/s/{story_id}/{ch_num}/");

                // Get chapter title from selector option caption (`N. Title` --> `Title`)
                let text: String = opt.text().collect();
                let title_raw = text.trim().to_string();
                let title = re_title
                    .find(&title_raw)
                    .map(|m| m.as_str().trim().to_string())
                    .unwrap_or(title_raw);

                // Add chapter to list
                chapters.push(ChapterUrl { source_url, title });
                count += 1;
            }
            if count > 0 {
                break; // only use first select with chapters (top nav)
            }
        }
        if chapters.is_empty() {
            return Err(String::from("No chapter links found"));
        }
        return Ok(chapters);
    }

    fn find_content(&self, html: &str) -> Result<String, String> {
        let doc = Html::parse_document(html);
        let sel = Selector::parse("div#storytext, div#storycontent").unwrap();
        for node in doc.select(&sel) {
            let inner = node.inner_html();
            if !inner.is_empty() {
                return Ok(inner);
            }
        }
        return Err(String::from("No chapter content found"));
    }

    fn preprocess(&self, html: &str) -> String {
        return html.to_string();
    }

    fn extract_meta(&self, html: &str, _base_url: &str) -> EpubMetaInfo {
        let mut meta = EpubMetaInfo::default();
        let doc = Html::parse_document(html);
        let title_sel = Selector::parse("title").unwrap();

        // Get title
        if let Some(node) = doc.select(&title_sel).next() {
            let text: String = node.text().collect();
            let t = text.trim().to_string();
            // FFN title format: "Story Title | FanFiction" or "Story Title Chapter N: ..., a fandom fanfic | FanFiction"
            let base = t.split(" | FanFiction").next().unwrap_or(&t);
            let bt = base.trim().to_string();
            // Strip chapter suffix: " Chapter N: Title, a fandom fanfic"
            let re = Regex::new(r" Chapter \d+:.*, a .* fanfic").unwrap();
            meta.title = re.replace(&bt, "").trim().to_string();
        }

        // Get author information
        if meta.author.is_empty() {
            let author_sel = Selector::parse("div#authorLinkDiv a, a[href^='/authors/'], a[href^='/u/'], meta[name='author'], meta[property='og:author']").unwrap();
            for node in doc.select(&author_sel) {
                let text: String = match node.attr("content") {
                    Some(content) => content.trim().to_string(),
                    None => node.text().collect::<String>().trim().to_string(),
                };
                if !text.is_empty() {
                    meta.author = text;
                    break;
                }
            }
        }

        // TODO: get language
        // TODO: get description/synopsis
        meta.publisher = String::from("FanFiction.net");
        // TODO: get date published
        // TODO: get if complete
        return meta;
    }

    fn find_cover_url(&self, html: &str, base_url: &str) -> Option<String> {
        let doc = Html::parse_document(html);
        let img_sel = Selector::parse("img.cimage").unwrap();
        for node in doc.select(&img_sel) {
            let cls = node.attr("class");
            // Skip lazy-load placeholders: class='lazy cimage ' has a 'lazy' token.
            if cls.is_some() && cls.unwrap().split_whitespace().any(|x| x == "lazy") {
                continue;
            }
            let src = node.attr("src");
            if let Some(s) = src
                && !s.trim().is_empty()
            {
                if s.trim().starts_with("/") {
                    let parts: Vec<String> = base_url.split("://").map(|x| x.to_string()).collect();
                    let scheme = parts
                        .first()
                        .cloned()
                        .unwrap_or_else(|| "https".to_string());
                    let rest = parts.last().cloned().unwrap_or_default();
                    let rest_parts: Vec<String> = rest.split('/').map(|x| x.to_string()).collect();
                    let domain = rest_parts.first().cloned().unwrap_or_default();
                    let url = if s.ends_with("/75/") {
                        format!(
                            "{scheme}://{domain}{}/180/",
                            s.strip_suffix("/75/").unwrap()
                        )
                    } else {
                        format!("{scheme}://{domain}{s}")
                    };
                    return Some(url);
                }
                return Some(s.trim().to_string());
            }
        }
        return None;
    }
}
