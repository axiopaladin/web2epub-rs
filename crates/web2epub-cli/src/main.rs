//! web2epub-cli: command-line entry point.

use web2epub_core::{build_epub, ChapterContent, HttpClient, WebParser};
use web2epub_royalroad::RoyalRoadParser;

#[tokio::main]
async fn main() {
    let mut url = String::new();
    let mut output = "output.epub".to_string();
    let argv: Vec<String> = std::env::args().collect();
    let mut i = 1;
    while i < argv.len() {
        match argv[i].as_str() {
            "-u" | "--url" => {
                if i + 1 < argv.len() {
                    i += 1;
                    url = argv[i].clone();
                }
            }
            "-o" | "--output" => {
                if i + 1 < argv.len() {
                    i += 1;
                    output = argv[i].clone();
                }
            }
            "-h" | "--help" | "-?" => {
                println!("Usage: web2epub-cli -u <url> [-o <output.epub>]");
                return;
            }
            _ => {}
        }
        i += 1;
    }

    if url.is_empty() {
        eprintln!("Usage: web2epub-cli -u <url> [-o <output.epub>]");
        std::process::exit(1);
    }

    let http = HttpClient::new();
    let parser = RoyalRoadParser::default();

    // Fetch the fiction root page to get chapter list + metadata
    let html_str = match http.fetch_text(&url).await {
        Ok(text) => text,
        Err(e) => {
            eprintln!("Fetch failed: {e}");
            std::process::exit(1);
        },
    };

    let chapters = parser.get_chapter_urls(&html_str, &url).unwrap_or_else(|e| panic!("get_chapter_urls: {e}"));
    println!("Found {} chapters", chapters.len());

    if chapters.is_empty() {
        eprintln!("No chapters found. Try a fiction root URL, not a single chapter.");
        std::process::exit(1);
    }

    let meta = parser.extract_meta(&html_str, &url);
    let cover_url = parser.find_cover_url(&html_str);
    println!("Title: {}", meta.title);
    println!("Author: {}", meta.author);
    println!("Cover: {}", cover_url.unwrap_or("none".to_string()));

    // Fetch each chapter
    let mut chapter_contents: Vec<ChapterContent> = Vec::new();
    for (i, ch) in chapters.iter().enumerate() {
        println!("Fetching chapter {}...", i + 1);
        let ch_html_res = http.fetch_text(&ch.source_url).await;
        let ch_str = match ch_html_res {
            Ok(text) => text,
            Err(e) => {
                eprintln!("Chapter fetch failed: {e}");
                std::process::exit(1);
            },
        };
        let cleaned = parser.preprocess(&ch_str);
        let content_res = parser.find_content(&cleaned);
        let content_html = match content_res {
            Ok(c) => c,
            Err(e) => {
                eprintln!("find_content failed: {e}");
                std::process::exit(1);
            },
        };
        let xhtml = parser.content_to_xhtml(&content_html);
        chapter_contents.push(ChapterContent {
            source_url: ch.source_url.clone(),
            title: ch.title.clone(),
            html: xhtml,
        });
    }

    let cover_img: Option<Vec<u8>> = None;
    let out_path: std::path::PathBuf = std::path::PathBuf::from(output.clone());
    build_epub(&meta, &chapter_contents, cover_img, &out_path).map_err(|e| {
        eprintln!("EPUB build failed: {e}");
        std::process::exit(1);
    });

    println!("Wrote {}", output);
}
