//! FanFiction.net provider for web2epub-rs.

use html_cleaning::{HtmlCleaner, presets};
use regex::Regex;
use scraper::{Html, Selector};
use web2epub_core::{ChapterUrl, EpubMetaInfo, VolumeMeta, WebParser};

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
        // Extract story_id from base_url like "https://www.fanfiction.net/s/14090432/2"
        let re_res = Regex::new(r"/s/(\d+)");
        if re_res.is_err() {
            return Err("regex error".to_string());
        }
        let re = re_res.unwrap();
        let story_id = if let Some(m) = re.find(base_url) {
            let parts: Vec<String> = m.as_str().split('/').map(|s| s.to_string()).collect();
            parts.last().cloned().unwrap_or_else(|| "0".to_string())
        } else {
            "0".to_string()
        };

        let doc = Html::parse_document(html);
        let sel = Selector::parse("select#chap_select, select#jump").unwrap();
        let mut chapters: Vec<ChapterUrl> = Vec::new();
        for node in doc.select(&sel) {
            let opt_sel = Selector::parse("option").unwrap();
            let mut count = 0;
            for opt in node.select(&opt_sel) {
                let value = opt.attr("value");
                if value.is_none() {
                    continue;
                }
                let ch_num = value.unwrap().trim();
                if ch_num.is_empty() {
                    continue;
                }
                let text: String = opt.text().collect();
                let title_raw = text.trim().to_string();
                // Strip chapter-number prefix like "1. " or "1 - ".
                let title_re_res = Regex::new(r"^\d+\s*[\.\-–]\s*");
                let title = if title_re_res.is_ok() {
                    title_re_res
                        .unwrap()
                        .replace(&title_raw, "")
                        .trim()
                        .to_string()
                } else {
                    title_raw
                };
                let source_url = format!("https://www.fanfiction.net/s/{story_id}/{ch_num}/");
                chapters.push(ChapterUrl {
                    source_url: source_url,
                    title: title,
                });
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

    /// Extract metadata: title and author from <title> and author link.
    fn extract_meta(&self, html: &str, _base_url: &str) -> EpubMetaInfo {
        let mut meta = EpubMetaInfo::default();
        let doc = Html::parse_document(html);
        let title_sel = Selector::parse("title").unwrap();
        for node in doc.select(&title_sel) {
            let text: String = node.text().collect();
            let t = text.trim().to_string();
            // FFN title format: "Story Title | FanFiction" or "Story Title Chapter N: ..., a fandom fanfic | FanFiction"
            let base = t.split(" | FanFiction").next().unwrap_or(&t);
            let bt = base.trim().to_string();
            // Strip chapter suffix: " Chapter N: Title, a fandom fanfic"
            let re_res = Regex::new(r" Chapter \d+:.*, a .* fanfic");
            if re_res.is_ok() {
                let re = re_res.unwrap();
                meta.title = re.replace(&bt, "").trim().to_string();
            } else {
                meta.title = bt;
            }
            break;
        }
        if meta.author.is_empty() {
            let author_sel = Selector::parse("div#authorLinkDiv a, a[href^='/authors/'], a[href^='/u/'], meta[name='author'], meta[property='og:author']").unwrap();
            for node in doc.select(&author_sel) {
                let content = node.attr("content");
                let text: String;
                if content.is_some() {
                    text = content.unwrap().trim().to_string();
                } else {
                    let ct: String = node.text().collect();
                    text = ct.trim().to_string();
                }
                if !text.is_empty() {
                    meta.author = text;
                    break;
                }
            }
        }
        meta.publisher = String::from("FanFiction.net");
        return meta;
    }

    /// FFN doesn't expose any sort of sub-book organization, only chapters.
    fn get_volumes(&self, _html: &str) -> Vec<VolumeMeta> {
        return Vec::new();
    }

    fn find_cover_url(&self, html: &str, base_url: &str) -> Option<String> {
        let doc = Html::parse_document(html);
        let img_sel = Selector::parse("img.cimage").unwrap();
        for node in doc.select(&img_sel) {
            let cls = node.attr("class");
            // Skip lazy-load placeholders: class='lazy cimage ' has a 'lazy' token.
            if let Some(c) = cls {
                if c.split_whitespace().any(|x| x == "lazy") {
                    continue;
                }
            }
            let src = node.attr("src");
            if src.is_some() {
                let s = src.unwrap().trim().to_string();
                if !s.is_empty() {
                    if s.starts_with("/") {
                        let parts: Vec<String> =
                            base_url.split("://").map(|x| x.to_string()).collect();
                        let scheme = parts
                            .first()
                            .cloned()
                            .unwrap_or_else(|| "https".to_string());
                        let rest = parts.last().cloned().unwrap_or_default();
                        let rest_parts: Vec<String> =
                            rest.split('/').map(|x| x.to_string()).collect();
                        let domain = rest_parts.first().cloned().unwrap_or_default();
                        if s.ends_with("/75/") {
                            return Some(format!(
                                "{}://{}{}{}",
                                scheme,
                                domain,
                                s.strip_suffix("/75/").unwrap(),
                                "/180/" // Higher resolution
                            ));
                        }
                        return Some(format!("{}://{}{}", scheme, domain, s));
                    }
                    return Some(s);
                }
            }
        }
        return None;
    }

    /// Convert chapter HTML to clean XHTML for EPUB.
    fn content_to_xhtml(&self, html: &str) -> String {
        return clean_html(html);
    }
}

// Cleaner with standard preset, but disabled `normalize_whitespace` to preserve legitimate
// whitespace around inline elements (e.g. <span> underlines).
pub fn clean_html(html: &str) -> String {
    let options = {
        let mut standard = presets::standard();
        standard.normalize_whitespace = false; // preserve whitespace in inline spans
        standard
    };
    let cleaner = HtmlCleaner::with_options(options);
    let doc = dom_query::Document::from(html);
    cleaner.clean(&doc);
    return doc.html().to_string();
}
