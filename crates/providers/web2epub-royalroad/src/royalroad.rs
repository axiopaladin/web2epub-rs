//! RoyalRoad provider implementation.

use html_cleaning::{HtmlCleaner, presets};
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
        let full = m.unwrap().as_str();
        let start_idx = full.find('[').unwrap_or(0);
        let end_idx = full.rfind(']').unwrap_or(full.len() - 1);
        let json_str = &full[start_idx..=end_idx];
        let parsed = match serde_json::from_str::<Value>(json_str) {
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

    /// Parse the volume list from the page's `window.volumes = [...]` JSON blob.
    /// Returns (id, title, cover, order) tuples sorted by order.
    fn volumes_from_window_volumes(html: &str) -> Vec<(String, String, String, usize)> {
        let re_res = Regex::new(r#"window\.volumes\s*=\s*(\[[\s\S]*?\]);"#);
        if re_res.is_err() {
            return Vec::new();
        }
        let re = re_res.unwrap();
        let m = re.find(html);
        if m.is_none() {
            return Vec::new();
        }
        let full = m.unwrap().as_str();
        let start_idx = full.find('[').unwrap_or(0);
        let end_idx = full.rfind(']').unwrap_or(full.len() - 1);
        let json_str = &full[start_idx..=end_idx];
        let parsed = match serde_json::from_str::<Value>(json_str) {
            Ok(v) => v,
            Err(_) => return Vec::new(),
        };
        let mut vols: Vec<(String, String, String, usize)> = Vec::new();
        if let Some(arr) = parsed.as_array() {
            for item in arr {
                if let Some(obj) = item.as_object() {
                    let mut id: String = String::new();
                    let mut title: String = String::new();
                    let mut cover: String = String::new();
                    let mut order: usize = 0;
                    for (k, v) in obj.iter() {
                        match k.as_str() {
                            "id" => {
                                if v.is_u64() {
                                    id = v.as_u64().map(|n| n.to_string()).unwrap_or_default();
                                } else {
                                    id = v.as_str().unwrap_or("").to_string();
                                }
                            }
                            "title" => title = v.as_str().unwrap_or("").to_string(),
                            "cover" => cover = v.as_str().unwrap_or("").to_string(),
                            "order" => {
                                if v.is_u64() {
                                    order = v.as_u64().unwrap_or(0) as usize;
                                }
                            }
                            _ => {}
                        }
                    }
                    vols.push((id, title, cover, order));
                }
            }
        }
        vols.sort_by_key(|v| v.3);
        vols
    }

    /// Extract volume-id from each chapter row in reading order.
    fn chapter_volume_ids(html: &str) -> Vec<String> {
        let doc = Html::parse_document(html);
        let tr_sel = Selector::parse("tr.chapter-row[data-volume-id]").unwrap();
        let mut ids: Vec<String> = Vec::new();
        for node in doc.select(&tr_sel) {
            let vid = node.attr("data-volume-id");
            if vid.is_some() {
                ids.push(vid.unwrap().to_string());
            }
        }
        ids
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
        // Title detection
        let title_sel = Selector::parse("div.fic-header div.col h1").unwrap();
        for node in doc.select(&title_sel) {
            let text: String = node.text().collect();
            if !text.trim().is_empty() {
                meta.title = text.trim().to_string();
                break;
            }
        }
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

    fn find_cover_url(&self, html: &str, _base_url: &str) -> Option<String> {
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

    fn get_volumes(&self, html: &str) -> Vec<VolumeMeta> {
        let vol_jsons = RoyalRoadParser::volumes_from_window_volumes(html);
        if vol_jsons.is_empty() {
            return Vec::new();
        }
        let chapter_vids = RoyalRoadParser::chapter_volume_ids(html);
        let mut volumes: Vec<VolumeMeta> = Vec::new();
        for (i, v) in vol_jsons.iter().enumerate() {
            let vid = v.0.clone();
            let mut indices: Vec<usize> = Vec::new();
            for (ch_idx, row_vid) in chapter_vids.iter().enumerate() {
                if *row_vid == vid {
                    indices.push(ch_idx);
                }
            }
            if indices.is_empty() {
                continue;
            }
            volumes.push(VolumeMeta {
                title: v.1.clone(),
                index: i,
                indices: indices,
                completed: None,
                cover_url: if v.2.is_empty() {
                    None
                } else {
                    Some(v.2.clone())
                },
            });
        }
        volumes
    }

    fn content_to_xhtml(&self, html: &str) -> String {
        let cleaner = HtmlCleaner::with_options(presets::standard());
        let doc = dom_query::Document::from(html);
        cleaner.clean(&doc);
        doc.html().to_string()
    }
}
