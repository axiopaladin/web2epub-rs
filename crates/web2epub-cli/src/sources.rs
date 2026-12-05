use crate::macros::source_enum;
use web2epub_core::{ChapterUrl, EpubMetaInfo, VolumeMeta, WebParser};

// Parser for each source:
use web2epub_fanficnet::FanficNetParser;
use web2epub_royalroad::RoyalRoadParser;

// Macro creates `enum Source` that implements WebParser for all sources provided here
source_enum! [
    RoyalRoad, RoyalRoadParser;
    FanficNet, FanficNetParser;
];

pub fn find_parser(url: impl Into<String>) -> Option<Source> {
    let host = url_to_host(url);
    return Source::from_host(host.as_str());
}

/// Extracts only the host from a URL.
/// E.g. "https://www.example.com/path/to/file.html" -> "www.example.com"
pub fn url_to_host(url: impl Into<String>) -> String {
    let parts: Vec<String> = url.into().split("://").map(|s| s.to_string()).collect();
    let rest = parts.last().cloned().unwrap_or_default();
    let host = rest.split('/').next().unwrap_or("");
    return host.to_string();
}
