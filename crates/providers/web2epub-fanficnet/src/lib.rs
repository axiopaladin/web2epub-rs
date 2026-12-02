//! FanFiction.net provider for web2epub-rs.

use scraper::{Html, Selector};
use web2epub_core::{ChapterUrl, EpubMetaInfo, VolumeMeta, WebParser};

/// FanficNetParser: handles fanfiction.net stories.
#[derive(Debug, Clone, Default)]
pub struct FanficNetParser {}

impl WebParser for FanficNetParser {
    fn supported_hosts(&self) -> Vec<String> {
        return vec![String::from("fanfiction.net")];
    }

    fn get_chapter_urls(&self, html: &str, _base_url: &str) -> Result<Vec<ChapterUrl>, String> {
        let _doc = Html::parse_document(html);
        let chapters: Vec<ChapterUrl> = Vec::new();
        // TODO: `<select id=chap_select>` object on www, `<select id="jump">` on mobile
        if chapters.is_empty() {
            return Err(String::from("No chapter links found"));
        }
        return Ok(chapters);
    }

    fn find_content(&self, html: &str) -> Result<String, String> {
        let _doc = Html::parse_document(html);
        // TODO: `<div id="storytext">` on www, `<div id="storycontent">` on mobile
        return Err(String::from("No chapter content found"));
    }

    /// Preprocess: remove unwanted elements from html
    fn preprocess(&self, html: &str) -> String {
        // TODO
        return html.to_string();
    }

    /// Extract metadata from story page title + meta.
    fn extract_meta(&self, html: &str, _base_url: &str) -> EpubMetaInfo {
        let mut meta = EpubMetaInfo::default();
        let _doc = Html::parse_document(html);
        // TODO: not sure, will have to consult other scrapers for reference algorithm
        meta.publisher = String::from("FanFiction.net");
        return meta;
    }

    /// FFN doesn't expose any sort of sub-book organization, only chapters
    fn get_volumes(&self, _html: &str) -> Vec<VolumeMeta> {
        return Vec::new();
    }

    fn find_cover_url(&self, html: &str) -> Option<String> {
        let _doc = Html::parse_document(html);
        // TODO: `<img class="cimage ">` on www, not shown on mobile
        return None;
    }

    /// Convert chapter HTML to clean XHTML for EPUB.
    fn content_to_xhtml(&self, html: &str) -> String {
        return html.to_string();
    }
}
