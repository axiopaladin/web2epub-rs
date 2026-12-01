//! web2epub-cli: command-line entry point.

use web2epub_core::{ChapterContent, HttpClient, WebParser, build_epub};
use web2epub_royalroad::RoyalRoadParser;

fn sanitize_filename(s: &str) -> String {
    s.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '_'
            }
        })
        .collect::<String>()
}

#[tokio::main]
async fn main() {
    let mut url = String::new();
    let mut output = "output.epub".to_string();
    let mut export_mode = String::from("single");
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
            "--export-mode" => {
                if i + 1 < argv.len() {
                    i += 1;
                    export_mode = argv[i].clone();
                }
            }
            "-h" | "--help" | "-?" => {
                println!(
                    "Usage: web2epub-cli -u <url> [-o <output.epub>] [--export-mode single|split]"
                );
                return;
            }
            _ => {}
        }
        i += 1;
    }

    if url.is_empty() {
        eprintln!("Usage: web2epub-cli -u <url> [-o <output.epub>] [--export-mode single|split]");
        std::process::exit(1);
    }

    let mut http = HttpClient::new();
    let parser = RoyalRoadParser::default();

    // Fetch the fiction root page to get chapter list + metadata.
    // ghostwire handles Cloudflare anti-bot challenges automatically.
    let html_str = match http.fetch_text(&url).await {
        Ok(text) => text,
        Err(e) => {
            eprintln!("Fetch failed: {e}");
            std::process::exit(1);
        }
    };

    let chapters = parser
        .get_chapter_urls(&html_str, &url)
        .unwrap_or_else(|e| panic!("get_chapter_urls: {e}"));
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
            }
        };
        let cleaned = parser.preprocess(&ch_str);
        let content_res = parser.find_content(&cleaned);
        let content_html = match content_res {
            Ok(c) => c,
            Err(e) => {
                eprintln!("find_content failed: {e}");
                std::process::exit(1);
            }
        };
        let xhtml = parser.content_to_xhtml(&content_html);
        chapter_contents.push(ChapterContent {
            source_url: ch.source_url.clone(),
            title: ch.title.clone(),
            html: xhtml,
        });
    }

    let cover_img: Option<Vec<u8>> = None;

    if export_mode == "split" && !meta.volumes.is_empty() {
        for vol in &meta.volumes {
            let mut vol_indices = vol.indices.clone();
            vol_indices.retain(|&i| i < chapter_contents.len());
            let vol_chapters: Vec<ChapterContent> = vol_indices
                .iter()
                .map(|&i| chapter_contents[i].clone())
                .collect::<Vec<ChapterContent>>();
            let vol_filename = format!(
                "{}_vol_{:02}.epub",
                sanitize_filename(&meta.title),
                vol.index + 1
            );
            let vol_path: std::path::PathBuf = std::path::PathBuf::from(vol_filename.clone());
            build_epub(&meta, &vol_chapters, cover_img.clone(), &vol_path).map_err(|e| {
                eprintln!("EPUB build failed for volume {}: {e}", vol.index + 1);
                std::process::exit(1);
            });
            println!("Wrote {}", vol_filename);
        }
    } else {
        let out_path: std::path::PathBuf = std::path::PathBuf::from(output.clone());
        build_epub(&meta, &chapter_contents, cover_img, &out_path).map_err(|e| {
            eprintln!("EPUB build failed: {e}");
            std::process::exit(1);
        });
        println!("Wrote {}", output);
    }
}
