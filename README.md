# web2epub-rs

A Rust CLI for fetching web novels and assembling them into nicely-formatted EPUB files.

Inspired by the Chrome/Firefox extension [dteviot/WebToEpub](https://github.com/dteviot/WebToEpub).

## Usage

To install from source:

```sh
git clone https://github.com/axiopaladin/web2epub-rs.git
cd web2epub-rs
cargo install --path crates/web2epub-cli
```

```sh
# Default mode: download and convert a single URL to a single EPUB
web2epub -u "https://royalroad.com/fiction/123" -o output.epub

# One EPUB per volume (if the source exposes volume information)
web2epub -u "https://royalroad.com/fiction/123" --split-volumes

# One EPUB per volume, with volumes inferred from chapter titles (not guaranteed correct!)
web2epub -u "https://fanfiction.net/s/123" --split-volumes --guess-volumes
```

### ⚠️ Disclaimer ⚠️

This tool bypasses Cloudflare anti-bot/anti-scraping protections via the
[ghostwire](https://github.com/nacht-org/ghostwire) crate. Those protections are in place for a good
reason, as malicious scrapers steal content and illegally redistribute it. We use it here because
this tool is intended for **personal use only**, simply moving your eyeballs in time from the
original online source to your e-reader or other offline device later on.

Please use this power responsibly. Only fetch content you have permission to read, do not spam sites
with excessive queries, and do not redistribute your downloaded epubs.

**You are responsible for your own usage of this tool and what it produces.**

## Development

Compile with `cargo build`. There are no outside dependencies: it's pure Rust all the way down.

### Major Dependencies

- **epub-builder**: EPUB (v2/v3) assembly
- **ghostwire**: HTTP client handling Cloudflare anti-bot challenges (IUAM, JS orchestration, Turnstile)
- **image**: Converting cover images to JPEG
- **scraper**: HTML parsing and CSS-selector based extraction
- **serde_json**: JSON parsing for `window.chapters` metadata

### Architecture

Cargo Workspace with one crate for the CLI, a core API crate that glues everything together, and a
collection of "provider" crates that each handle a separate source interface.

```
crates/
├── web2epub-core # Common API: WebParser trait, Http Client, EPUB assembly
├── providers     # Contains a crate for each supported source
│   ├── web2epub-fanficnet  # Fanfiction.net
│   └── web2epub-royalroad  # RoyalRoad.com
│
│ # ^ TODO: Add more sources here!
│
└── web2epub-cli  # Main CLI binary
```

### Adding New Sources (`WebParser` Providers)

Adding a new source is as simple as:
1. Add a new crate to `crates/providers` that implements the `WebParser` trait for the new source:

```rust
pub trait WebParser {
    fn supported_hosts(&self) -> Vec<String>;
    fn get_chapter_urls(&self, html: &str, base_url: &str) -> Result<Vec<ChapterUrl>, String>;
    fn find_content(&self, html: &str) -> Result<String, String>;
    fn preprocess(&self, html: &str) -> String;
    fn extract_meta(&self, html: &str, base_url: &str) -> EpubMetaInfo;
    fn get_volumes(&self, html: &str) -> Vec<VolumeMeta>;
    fn find_cover_url(&self, html: &str) -> Option<String>;
    fn content_to_xhtml(&self, html: &str) -> String;
}
```

2. Add your crate to the `source_enum!` macro in the CLI crate's
   [`sources.rs`](crates/web2epub-cli/src/sources.rs) (2 lines):

```rust
// Parser for each source:
use web2epub_fanficnet::FanficNetParser;
use web2epub_royalroad::RoyalRoadParser;
use YOUR_NEW_CRATE::YOUR_NEW_Parser; // <-- 🌱 add your crate here! 🌱

// Macro creates `enum Source` that implements WebParser for all sources provided here
source_enum! [
    RoyalRoad, RoyalRoadParser;
    FanficNet, FanficNetParser;
    NewSource, YOUR_NEW_Parser; // <-- 🌱 Format: `UniqueEnumValue, YourParserObject;` 🌱
];
```

### Volume Grouping

Long-running web novels often span multiple arcs or volumes. Sources that know their volume
structure can expose it via `get_volumes()`, returning `VolumeMeta` entries (with chapter `indices`)
and a `completed: Option<bool>` flag (completed/in-progress, or `None` for unknown). Providers that
don't expose volumes simply return an empty vector and the whole series is treated as a single
volume.

`ChapterUrl` is intentionally minimal (`source_url`, `title`). Volume grouping is tracked at the
higher level via `VolumeMeta`, and `EpubMetaInfo` carries `volumes: Vec<VolumeMeta>` and
`completed: Option<bool>`.
