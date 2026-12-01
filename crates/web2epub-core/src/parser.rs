//! Core parser trait and metadata types shared by all providers.

/// A chapter URL to fetch, in reading order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChapterUrl {
    pub source_url: String,
    pub title: String,
}

/// Metadata describing a single volume/arc within a series.
#[derive(Debug, Clone, Default)]
pub struct VolumeMeta {
    pub title: String,
    pub index: usize,
    /// 0-based indices of chapters that belong to this volume.
    pub indices: Vec<usize>,
    /// true = serial publication complete, false = ongoing, None = unknown.
    pub completed: Option<bool>,
    /// Volume's cover image URL if available.
    pub cover_url: Option<String>,
}

/// EPUB metadata extracted from a page.
#[derive(Debug, Clone, Default)]
pub struct EpubMetaInfo {
    pub title: String,
    pub author: String,
    pub language: String,
    pub subject: String,
    pub description: String,
    pub publisher: String,
    pub date_published: Option<String>,
    pub series_name: Option<String>,
    pub series_index: Option<String>,
    /// Volumes/arcs the title contains, if known.
    pub volumes: Vec<VolumeMeta>,
    /// true = serial publication complete, false = ongoing, None = unknown.
    pub completed: Option<bool>,
}

/// A parsed chapter with its HTML content ready for EPUB conversion.
#[derive(Debug, Clone)]
pub struct ChapterContent {
    pub source_url: String,
    pub title: String,
    pub html: String, // XHTML fragment (chapter-inner content)
}

/// Common interface every provider implements.
pub trait WebParser {
    /// Hostnames this parser handles (e.g. ["royalroad.com", "royalroadl.com"]).
    fn supported_hosts(&self) -> Vec<String>;

    /// Parse the chapter list from the fiction/index page HTML string.
    fn get_chapter_urls(&self, html: &str, base_url: &str) -> Result<Vec<ChapterUrl>, String>;

    /// Locate and return the chapter content root as an innerHTML string.
    fn find_content(&self, html: &str) -> Result<String, String>;

    /// Preprocess raw HTML string: remove watermarks, junk, unwanted classes, empty imgs.
    fn preprocess(&self, html: &str) -> String;

    /// Extract EPUB metadata from the fiction page HTML string.
    fn extract_meta(&self, html: &str, base_url: &str) -> EpubMetaInfo;

    /// Optional: return the volume/arc structure if known, otherwise return an empty Vec.
    fn get_volumes(&self, html: &str) -> Vec<VolumeMeta>;

    /// Find cover image URL if available.
    fn find_cover_url(&self, html: &str) -> Option<String>;

    /// Convert chapter HTML content to a clean XHTML string for the EPUB.
    fn content_to_xhtml(&self, html: &str) -> String;
}
