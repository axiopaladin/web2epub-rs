//! web2epub-core public API.

pub mod http;
pub mod parser;
pub mod epub;

pub use http::{HttpClient, RetryPolicy};
pub use parser::{ChapterContent, ChapterUrl, EpubMetaInfo, WebParser};
pub use epub::build_epub;
