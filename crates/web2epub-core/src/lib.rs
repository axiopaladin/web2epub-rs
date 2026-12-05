//! web2epub-core public API.

// Modules
pub mod epub;
pub mod http;
pub mod img;
pub mod parser;

// Exports
pub use epub::build_epub;
pub use http::HttpClient;
pub use img::fetch_jpeg;
pub use parser::{
    ChapterContent, ChapterUrl, EpubMetaInfo, VolumeMeta, WebParser, clean_html, guess_volumes,
};
