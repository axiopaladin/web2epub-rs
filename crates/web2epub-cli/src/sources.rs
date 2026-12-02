use web2epub_core::WebParser;

// Parser for each source:
use web2epub_royalroad::RoyalRoadParser;

/// Takes a URL and returns the corresponding WebParser object, if found.
/// To add support for a new source, this is where it should be added.
pub fn find_parser(url: impl Into<String>) -> Option<impl WebParser> {
    let host = url_to_host(url);

    // RoyalRoad
    let rr = RoyalRoadParser::default();
    if rr.supports_host(&host) {
        return Some(rr);
    }

    // TODO: Add more parsers here...

    // ^^^ Add more parsers here... ^^^

    // No matching host found:
    return None;
}

/// Extracts only the host from a URL.
/// E.g. "https://www.example.com/path/to/file.html" -> "www.example.com"
pub fn url_to_host(url: impl Into<String>) -> String {
    let parts: Vec<String> = url.into().split("://").map(|s| s.to_string()).collect();
    let rest = parts.last().cloned().unwrap_or_default();
    let host = rest.split('/').next().unwrap_or("");
    return host.to_string();
}
