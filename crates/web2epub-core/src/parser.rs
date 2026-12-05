//! Core parser trait and metadata types shared by all providers.

use html_cleaning::{HtmlCleaner, presets};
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
    fn get_volumes(&self, _html: &str) -> Vec<VolumeMeta> {
        return Vec::new();
    }

    /// Find cover image URL if available. Resolves relative URLs against base_url.
    fn find_cover_url(&self, html: &str, base_url: &str) -> Option<String>;

    /// Optional: Convert chapter HTML content to a clean XHTML string for the EPUB.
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

/// Fallback volume detection: try multiple heuristics to group chapters into volumes.
///
/// Priority: reset-grouping (chapter-number resets), then first-number grouping (volume prefixes).
/// Returns VolumeMeta entries if volumes are detected, otherwise empty.
pub fn guess_volumes(chapters: &[ChapterUrl]) -> Vec<VolumeMeta> {
    if chapters.len() < 4 {
        return Vec::new();
    }
    let num_re = Regex::new(r"\d+").unwrap();

    if let Some(volumes) = try_firstnumber_grouping(chapters, &num_re) {
        return volumes;
    }
    if let Some(volumes) = try_reset_grouping(chapters, &num_re) {
        return volumes;
    }
    return Vec::new();
}

/// Group chapters by chapter-number resets (last number in title).
fn try_reset_grouping(chapters: &[ChapterUrl], num_re: &Regex) -> Option<Vec<VolumeMeta>> {
    let mut seq: Vec<(usize, i32)> = Vec::new();
    for (i, ch) in chapters.iter().enumerate() {
        let matches: Vec<String> = num_re
            .find_iter(&ch.title)
            .map(|m| m.as_str().to_string())
            .collect();
        if matches.is_empty() {
            continue;
        }
        let last = matches.last().unwrap();
        let n = last.parse::<i32>().unwrap_or(0);
        if n <= 0 {
            continue;
        }
        seq.push((i, n));
    }
    if seq.len() < 3 {
        return None;
    }

    // Chapters with non-decreasing chapter numbers belong to the same volume;
    // a drop (reset) starts a new volume.
    let mut group_indices: Vec<Vec<usize>> = Vec::new();
    let mut current_indices: Vec<usize> = Vec::new();
    let mut prev_num: Option<i32> = None;
    for &(idx, n) in seq.iter() {
        if let Some(p) = prev_num
            && n < p
        {
            if !current_indices.is_empty() {
                group_indices.push(current_indices.clone());
            }
            current_indices.clear();
        }
        current_indices.push(idx);
        prev_num = Some(n);
    }
    if !current_indices.is_empty() {
        group_indices.push(current_indices);
    }

    return build_volumes(group_indices, chapters.len());
}

/// Group chapters by equal first number in title (e.g. "vol 1: ...", "vol 2: ...").
fn try_firstnumber_grouping(chapters: &[ChapterUrl], num_re: &Regex) -> Option<Vec<VolumeMeta>> {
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
    if seq.len() < 3 {
        return None;
    }

    // Group chapters with consecutive equal first numbers.
    let mut group_indices: Vec<Vec<usize>> = Vec::new();
    let mut current_indices: Vec<usize> = Vec::new();
    let mut prev_num: Option<i32> = None;
    for &(idx, n) in seq.iter() {
        if let Some(p) = prev_num
            && n != p
        {
            if !current_indices.is_empty() {
                group_indices.push(current_indices.clone());
            }
            current_indices.clear();
        }
        current_indices.push(idx);
        prev_num = Some(n);
    }
    if !current_indices.is_empty() {
        group_indices.push(current_indices);
    }

    return build_volumes(group_indices, chapters.len());
}

/// Validate group sizes and build VolumeMeta entries, filling gaps for numberless chapters.
fn build_volumes(group_indices: Vec<Vec<usize>>, total_chapters: usize) -> Option<Vec<VolumeMeta>> {
    // Assign each chapter index to a group, filling gaps for numberless chapters.
    let mut assigned: Vec<i32> = vec![-1; total_chapters];
    for (gi, indices) in group_indices.iter().enumerate() {
        for &idx in indices {
            if idx < total_chapters {
                assigned[idx] = gi as i32;
            }
        }
    }
    // forward fill
    for i in 1..total_chapters {
        if assigned[i] == -1 && assigned[i - 1] != -1 {
            assigned[i] = assigned[i - 1];
        }
    }
    // backward fill
    for i in (0..total_chapters).rev().skip(1) {
        if assigned[i] == -1 && assigned[i + 1] != -1 {
            assigned[i] = assigned[i + 1];
        }
    }

    let mut filled_indices: Vec<Vec<usize>> = Vec::new();
    for g in 0..group_indices.len() {
        let mut idxs: Vec<usize> = Vec::new();
        for (i, &a) in assigned.iter().enumerate() {
            if a as usize == g {
                idxs.push(i);
            }
        }
        filled_indices.push(idxs);
    }

    let num_groups = filled_indices.len();
    if num_groups < 2 {
        return None;
    }
    let total_numbered: usize = filled_indices.iter().map(|g| g.len()).sum();

    // Require average group size >= 2 (volumes group multiple chapters).
    if num_groups * 2 > total_numbered {
        return None;
    }

    // Don't accept one big group and a bunch of size-1 groups.
    let size_one_groups = filled_indices.iter().filter(|g| g.len() == 1).count();
    if (size_one_groups as f64) > ((num_groups as f64) * 0.5) {
        return None;
    }

    // Build and return the output list of volumes
    let mut volumes: Vec<VolumeMeta> = Vec::with_capacity(num_groups);
    for (gi, indices) in filled_indices.iter().enumerate() {
        let mut sorted_indices = indices.clone();
        sorted_indices.sort();
        volumes.push(VolumeMeta {
            title: "".to_string(),
            index: gi,
            indices: sorted_indices,
            completed: if gi < num_groups - 1 {
                Some(true)
            } else {
                None
            },
            cover_url: None,
        });
    }
    return Some(volumes);
}
