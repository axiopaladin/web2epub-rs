//! Core parser trait and metadata types shared by all providers.

use regex::Regex;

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

    /// If this parser supports the provided host
    fn supports_host(&self, host: impl Into<String>) -> bool {
        let host_string = host.into();
        for supported in self.supported_hosts() {
            if host_string.ends_with(supported.as_str()) {
                return true;
            }
        }
        return false;
    }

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

    /// Find cover image URL if available. Resolves relative URLs against base_url.
    fn find_cover_url(&self, html: &str, base_url: &str) -> Option<String>;

    /// Convert chapter HTML content to a clean XHTML string for the EPUB.
    fn content_to_xhtml(&self, html: &str) -> String;
}

/// Fallback volume detection: group chapters by the first number in their titles.
/// Returns VolumeMeta entries if the numbers increment rarely (volume-like) rather
/// than every chapter (chapter-like). Returns empty if no volume structure detected.
pub fn guess_volumes(chapters: &[ChapterUrl]) -> Vec<VolumeMeta> {
    if chapters.len() < 4 {
        return Vec::new();
    }
    let num_re_res = Regex::new(r"\d+");
    if num_re_res.is_err() {
        return Vec::new();
    }
    let num_re = num_re_res.unwrap();

    let mut seq: Vec<(usize, i32)> = Vec::new();
    for (i, ch) in chapters.iter().enumerate() {
        let m = num_re.find(&ch.title);
        if m.is_none() {
            continue;
        }
        let n = m.unwrap().as_str().parse::<i32>().unwrap_or(0);
        if n <= 0 {
            continue;
        }
        seq.push((i, n));
    }

    if seq.len() < 4 {
        return Vec::new();
    }

    // monotonic non-decreasing check
    let mut prev = seq[0].1;
    for k in 1..seq.len() {
        let n = seq[k].1;
        if n < prev {
            return Vec::new();
        }
        prev = n;
    }

    // group consecutive equal numbers
    let mut groups: Vec<(i32, Vec<usize>)> = Vec::new();
    let mut current_num = seq[0].1;
    let mut current_indices: Vec<usize> = Vec::new();
    current_indices.push(seq[0].0);
    for k in 1..seq.len() {
        let (idx, n) = seq[k];
        if n == current_num {
            current_indices.push(idx);
        } else {
            groups.push((current_num, current_indices));
            current_num = n;
            current_indices = vec![idx];
        }
    }
    groups.push((current_num, current_indices));

    if groups.len() < 2 {
        return Vec::new();
    }

    let total_numbered = seq.len();
    let num_groups = groups.len();

    let size_one_groups = groups.iter().filter(|g| g.1.len() == 1).count();
    if (size_one_groups as f64) > ((num_groups as f64) * 0.5) {
        return Vec::new();
    }

    // Require average group size >= 2 (volumes group multiple chapters).
    if num_groups * 2 > total_numbered {
        return Vec::new();
    }

    let mut volumes: Vec<VolumeMeta> = Vec::new();
    for (gi, (_num, indices)) in groups.iter().enumerate() {
        let mut sorted_indices = indices.clone();
        sorted_indices.sort();
        volumes.push(VolumeMeta {
            title: "".to_string(),
            index: gi,
            indices: sorted_indices,
            completed: None,
            cover_url: None,
        });
    }

    // Assume all volumes except the latest are complete
    let n_completed = volumes.len() - 1;
    for i in 0..n_completed {
        volumes[i].completed = Some(true);
    }
    return volumes;
}
