//! RoyalRoad provider implementation.

use regex::Regex;
use scraper::{Html, Selector};
use serde_json::Value;
use web2epub_core::{ChapterUrl, EpubMetaInfo, VolumeMeta, WebParser};

/// RoyalRoadParser: handles royalroad.com and royalroadl.com.
#[derive(Debug, Clone, Default)]
pub struct RoyalRoadParser {}

impl RoyalRoadParser {
    /// Parse the chapter list from the page's `window.chapters = [...]` JSON blob.
    fn chapters_from_window_chapters(
        html: &str,
        base_url: &str,
    ) -> Result<Vec<ChapterUrl>, String> {
        let re_res = Regex::new(r#"window\.chapters\s*=\s*(\[[\s\S]*?\]);"#);
        if re_res.is_err() {
            return Ok(Vec::new());
        }
        let re = re_res.unwrap();
        let m = re.find(html);
        if m.is_none() {
            return Ok(Vec::new());
        }
        let json_str = m.unwrap().as_str();
        let json_part = json_str.split('=').last().unwrap().trim();
        let value_opt = json_part.strip_suffix(";");
        let value = value_opt.unwrap_or(json_part).to_string();
        let parsed = match serde_json::from_str::<Value>(&value) {
            Ok(v) => v,
            Err(_) => return Ok(Vec::new()),
        };
        let mut chapters: Vec<ChapterUrl> = Vec::new();
        let parts: Vec<String> = base_url.split("://").map(|s| s.to_string()).collect();
        let scheme = parts
            .first()
            .cloned()
            .unwrap_or_else(|| "https".to_string());
        let rest = parts.last().cloned().unwrap_or_else(|| "".to_string());
        let rest_parts: Vec<String> = rest.split('/').map(|s| s.to_string()).collect();
        let domain = rest_parts.first().cloned().unwrap_or_default();
        let origin = format!("{}://{}", scheme, domain);
        let mut pathname = String::new();
        let mut first = true;
        for part in rest_parts.iter().skip(1) {
            if !first {
                pathname.push('/');
            }
            pathname.push_str(part);
            first = false;
        }
        if let Some(arr) = parsed.as_array() {
            for item in arr {
                if let Some(obj) = item.as_object() {
                    let mut url: Option<String> = None;
                    let mut title: String = String::new();
                    let mut id: Option<String> = None;
                    let mut slug: Option<String> = None;
                    for (k, v) in obj.iter() {
                        match k.as_str() {
                            "url" => url = v.as_str().map(|s| s.to_string()),
                            "title" => title = v.as_str().unwrap_or("").to_string(),
                            "id" => id = v.as_str().map(|s| s.to_string()),
                            "slug" => slug = v.as_str().map(|s| s.to_string()),
                            _ => {}
                        }
                    }
                    let raw_url = url.unwrap_or(format!(
                        "{}/{}/chapter/{}/{}",
                        origin,
                        pathname,
                        id.unwrap_or("0".to_string()),
                        slug.unwrap_or("x".to_string())
                    ));
                    let full_url = if raw_url.starts_with("http") {
                        raw_url
                    } else {
                        format!("{}{}", origin, raw_url)
                    };
                    chapters.push(ChapterUrl {
                        source_url: full_url,
                        title: title,
                    });
                }
            }
        }
        Ok(chapters)
    }
}

impl WebParser for RoyalRoadParser {
    fn supported_hosts(&self) -> Vec<String> {
        vec![
            String::from("royalroad.com"),
            String::from("royalroadl.com"),
        ]
    }

    fn get_chapter_urls(&self, html: &str, base_url: &str) -> Result<Vec<ChapterUrl>, String> {
        // Try window.chapters JSON first (redesign-proof)
        if let Ok(chapters) = RoyalRoadParser::chapters_from_window_chapters(html, base_url) {
            if !chapters.is_empty() {
                return Ok(chapters);
            }
        }
        // Fallback: parse <table id="chapters"> and extract hyperlinks
        let sel = Selector::parse("table#chapters").unwrap();
        let doc = Html::parse_document(html);
        let mut links: Vec<ChapterUrl> = Vec::new();
        for node in doc.select(&sel) {
            let a_sel = Selector::parse("a[href]").unwrap();
            for a in node.select(&a_sel) {
                let href = a.attr("href");
                let text: String = a.text().collect();
                if href.is_some() {
                    links.push(ChapterUrl {
                        source_url: href.unwrap().to_string(),
                        title: text.trim().to_string(),
                    });
                }
            }
        }
        if links.is_empty() {
            return Err("no chapters found".to_string());
        }
        Ok(links)
    }

    fn find_content(&self, html: &str) -> Result<String, String> {
        let sel = Selector::parse("div.chapter-inner").unwrap();
        let doc = Html::parse_document(html);
        for node in doc.select(&sel) {
            let inner = node.inner_html();
            if !inner.is_empty() {
                return Ok(inner);
            }
        }
        Err("no content found".to_string())
    }

    fn preprocess(&self, html: &str) -> String {
        // Remove <img> tags that have no src attribute (Rust regex has no lookahead).
        let img_re = Regex::new(r"<img[^>]*>").unwrap();
        let mut result = String::new();
        let mut last_end = 0;
        for m in img_re.find_iter(html) {
            let tag = m.as_str();
            result.push_str(&html[last_end..m.start()]);
            if tag.contains("src=") {
                result.push_str(tag);
            }
            last_end = m.end();
        }
        result.push_str(&html[last_end..]);
        result
    }

    fn extract_meta(&self, html: &str, _base_url: &str) -> EpubMetaInfo {
        let mut meta = EpubMetaInfo::default();
        let doc = Html::parse_document(html);
        // Author: meta[property='books:author'] or div.fic-header a[href^='/profile/']
        let author_sel = Selector::parse("meta[property='books:author']").unwrap();
        for node in doc.select(&author_sel) {
            let content = node.attr("content");
            if content.is_some() {
                meta.author = content.unwrap().to_string().trim().to_string();
                break;
            }
        }
        if meta.author.is_empty() {
            let header_sel = Selector::parse("div.fic-header a[href^='/profile/']").unwrap();
            for node in doc.select(&header_sel) {
                let text: String = node.text().collect();
                if !text.trim().is_empty() {
                    meta.author = text.trim().to_string();
                    break;
                }
            }
        }
        meta
    }

    fn find_cover_url(&self, html: &str) -> Option<String> {
        let doc = Html::parse_document(html);
        let meta_img_sel =
            Selector::parse("meta[property='og:image'], meta[name='twitter:image']").unwrap();
        for node in doc.select(&meta_img_sel) {
            let content = node.attr("content");
            if content.is_some() {
                let c_owned = content.unwrap().to_string();
                let c = c_owned.trim();
                if !c.is_empty() {
                    return Some(c_owned.to_string());
                }
            }
        }
        let img_sel = Selector::parse("img.thumbnail, img[data-type='cover']").unwrap();
        for node in doc.select(&img_sel) {
            let src = node.attr("src");
            if src.is_some() {
                let s_owned = src.unwrap().to_string();
                let s = s_owned.trim();
                if !s.is_empty() {
                    return Some(s_owned.to_string());
                }
            }
        }
        None
    }

    fn get_volumes(&self, _html: &str) -> Vec<VolumeMeta> {
        // RoyalRoad's window.chapters JSON doesn't currently expose volume structure,
        // so default to no explicit volumes. Providers that know their volume layout
        // can parse it and return VolumeMeta entries with chapter indices.
        Vec::new()
    }

    fn content_to_xhtml(&self, html: &str) -> String {
        // Convert chapter content to clean markdown/XHTML via htmd
        htmd::convert(html).unwrap_or_else(|e| format!("<!-- htmd error: {} -->\n{}", e, html))
    }
}
