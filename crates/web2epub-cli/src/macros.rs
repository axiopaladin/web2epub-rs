/// Generates the full Source enum and the matching tree of implementations for all its variants.
/// All provided classes MUST implement their own WebParser trait.
macro_rules! source_enum {
    [$($token:tt, $class:ident);* ;] => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum Source {
            $($token, )*
        }
        impl WebParser for Source {
            fn supported_hosts(&self) -> Vec<String> {
                match self {
                    $(Source::$token => $class::default().supported_hosts()),*
                }
            }
            fn get_chapter_urls(&self, html: &str, base_url: &str) -> Result<Vec<ChapterUrl>, String> {
                match self {
                    $(Source::$token => $class::default().get_chapter_urls(html, base_url)),*
                }
            }
            fn find_content(&self, html: &str) -> Result<String, String> {
                match self {
                    $(Source::$token => $class::default().find_content(html)),*
                }
            }
            fn preprocess(&self, html: &str) -> String {
                match self {
                    $(Source::$token => $class::default().preprocess(html)),*
                }
            }
            fn extract_meta(&self, html: &str, base_url: &str) -> EpubMetaInfo {
                match self {
                    $(Source::$token => $class::default().extract_meta(html, base_url)),*
                }
            }
            fn get_volumes(&self, html: &str) -> Vec<VolumeMeta> {
                match self {
                    $(Source::$token => $class::default().get_volumes(html)),*
                }
            }
            fn find_cover_url(&self, html: &str, base_url: &str) -> Option<String> {
                match self {
                    $(Source::$token => $class::default().find_cover_url(html, base_url)),*
                }
            }
            fn content_to_xhtml(&self, html: &str) -> String {
                match self {
                    $(Source::$token => $class::default().content_to_xhtml(html)),*
                }
            }
        }
        impl Source {
            pub fn from_host(host: &str) -> Option<Self> {
                $(if $class::default().supports_host(host) { return Some(Source::$token); })*
                // if none matched, default to None
                return None;
            }
        }
    };
}

pub(crate) use source_enum;
