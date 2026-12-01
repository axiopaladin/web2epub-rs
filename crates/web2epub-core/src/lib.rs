//! web2epub-core public API.

pub mod epub;
pub mod http;
pub mod parser;

pub use epub::build_epub;
pub use http::{HttpClient, RetryPolicy};
pub use parser::{ChapterContent, ChapterUrl, EpubMetaInfo, VolumeMeta, WebParser};
