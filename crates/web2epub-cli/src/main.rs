//! web2epub-cli: command-line entry point.

use web2epub_core::{
    ChapterContent, ChapterUrl, HttpClient, WebParser, build_epub, fetch_jpeg, guess_volumes,
};

mod macros;
mod sources;
use sources::find_parser;

/// Sanitizes a string to be safe for use as a file name.
fn sanitize_filename(s: &str) -> String {
    let mut candidate: String = String::new();
    for c in s.chars() {
        if c.is_ascii_alphanumeric() {
            candidate.push(c.to_ascii_lowercase());
        } else if candidate.is_empty() || candidate.ends_with('_') {
            continue; // No leading/trailing underscores
        } else {
            candidate.push('_'); // Non-alphanumerics become underscores
        }
    }
    return candidate;
}

#[tokio::main]
async fn main() {
    let mut url = String::new();
    let mut output = "output.epub".to_string();
    let mut export_mode = String::from("single");
    let mut has_output = false;
    let mut verbose = false;
    let mut guess_vs = false;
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
                    has_output = true;
                }
            }
            "--export-mode" => {
                if i + 1 < argv.len() {
                    i += 1;
                    export_mode = argv[i].clone();
                }
            }
            "--guess-volumes" => guess_vs = true,
            "-v" | "--verbose" => {
                verbose = true;
            }
            "-h" | "--help" | "-?" => {
                println!(concat!(
                    "Usage: web2epub-cli -u <url> [-o <output.epub>] [--export-mode single|split]",
                    " [-v/--verbose] [--guess-volumes]",
                ));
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

    let parser = find_parser(&url).unwrap_or_else(|| {
        eprintln!("No supported parser for URL: {}", &url);
        std::process::exit(1);
    });

    // Fetch the fiction root page to get chapter list + metadata.
    // ghostwire handles Cloudflare anti-bot challenges automatically.
    let mut http = HttpClient::new();
    if verbose {
        eprintln!("[fetch] root: {url}");
    }
    let html_str = match http.fetch_text_retry(&url, 7, 250).await {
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

    let mut meta = parser.extract_meta(&html_str, &url);
    if guess_vs {
        meta.volumes = guess_volumes(&chapters)
    } else {
        meta.volumes = parser.get_volumes(&html_str);
    }
    let cover_url = parser.find_cover_url(&html_str, &url);

    // Print metadata to update user on parsing progress
    println!("Title: {}", meta.title);
    println!("Author: {}", meta.author);
    if cover_url.is_some() {
        println!("Cover: {}", cover_url.as_ref().unwrap());
    }
    println!("Volumes: {}", meta.volumes.len());

    let base_title = sanitize_filename(&meta.title);
    let base_name = if base_title.is_empty() {
        "web2epub".to_string()
    } else {
        base_title
    };
    if !has_output {
        output = format!("{}.epub", base_name);
    }

    if export_mode == "split" && meta.volumes.len() > 1 {
        // Spawn one child per volume; each fetches its own chapters in parallel.
        let mut tasks: Vec<tokio::task::JoinHandle<()>> = Vec::with_capacity(meta.volumes.len());
        for vol in &meta.volumes {
            let vol_idx = vol.index;
            let vol_filename: String;
            if vol.title.len() > 0 {
                vol_filename = format!(
                    "{}_vol_{:02}_{}.epub",
                    &output.strip_suffix(".epub").unwrap_or(&output),
                    vol_idx + 1,
                    sanitize_filename(&vol.title)
                );
            } else {
                vol_filename = format!(
                    "{}_vol_{:02}.epub",
                    &output.strip_suffix(".epub").unwrap_or(&output),
                    vol_idx + 1
                );
            }
            let vol_chapter_urls: Vec<ChapterUrl> = vol
                .indices
                .iter()
                .filter(|&i| *i < chapters.len())
                .map(|&i| chapters[i].clone())
                .collect::<Vec<ChapterUrl>>();
            let meta_clone = meta.clone();
            let t_url = url.clone();
            let vol_cover_data: Option<(Vec<u8>, String)>;
            if vol.cover_url.is_some() {
                vol_cover_data = fetch_jpeg(&mut http, vol.cover_url.as_ref().unwrap()).await
            } else {
                // Fall back to overall story's cover image
                vol_cover_data = fetch_jpeg(&mut http, cover_url.as_ref().unwrap()).await
            };
            let task = tokio::spawn(async move {
                let t_parser = find_parser(&t_url).unwrap_or_else(|| {
                    eprintln!("No supported parser for URL: {}", &t_url);
                    std::process::exit(1);
                });
                let mut http = HttpClient::new();
                let mut vol_chapters: Vec<ChapterContent> = Vec::new();
                for (ci, ch) in vol_chapter_urls.iter().enumerate() {
                    if verbose {
                        eprintln!(
                            "[fetch] volume {} chapter {} ({})",
                            vol_idx + 1,
                            ci + 1,
                            &ch.source_url
                        );
                    } else {
                        println!("Volume {} chapter {}: fetching...", vol_idx + 1, ci + 1);
                    }
                    let ch_html_res = http.fetch_text_retry(&ch.source_url, 7, 250).await;
                    let ch_str = match ch_html_res {
                        Ok(text) => text,
                        Err(e) => {
                            eprintln!("Chapter fetch failed: {e}");
                            std::process::exit(1);
                        }
                    };
                    let cleaned = t_parser.preprocess(&ch_str);
                    let content_res = t_parser.find_content(&cleaned);
                    let content_html = match content_res {
                        Ok(c) => c,
                        Err(e) => {
                            eprintln!("find_content failed: {e}");
                            std::process::exit(1);
                        }
                    };
                    let xhtml = t_parser.content_to_xhtml(&content_html);
                    vol_chapters.push(ChapterContent {
                        source_url: ch.source_url.clone(),
                        title: ch.title.clone(),
                        html: xhtml,
                    });
                }
                let vol_path: std::path::PathBuf = std::path::PathBuf::from(vol_filename.clone());
                build_epub(&meta_clone, &vol_chapters, vol_cover_data, &vol_path).map_err(|e| {
                    eprintln!("EPUB build failed for volume {}: {e}", vol_idx + 1);
                    std::process::exit(1);
                });
                println!("Wrote {}", vol_filename);
            });
            tasks.push(task);
        }
        for t in &mut tasks {
            let _ = t.await;
        }
    } else {
        // Single mode: fetch all chapters sequentially, then build one EPUB.
        let mut chapter_contents: Vec<ChapterContent> = Vec::new();
        for (i, ch) in chapters.iter().enumerate() {
            if verbose {
                eprintln!("[fetch] chapter {} ({})", i + 1, &ch.source_url);
            } else {
                println!("Fetching chapter {}...", i + 1);
            }
            let ch_html_res = http.fetch_text_retry(&ch.source_url, 7, 250).await;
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
        let cover_img: Option<(Vec<u8>, String)>;
        if cover_url.is_some() {
            cover_img = fetch_jpeg(&mut http, cover_url.unwrap()).await;
        } else {
            cover_img = None
        }
        let out_path: std::path::PathBuf = std::path::PathBuf::from(output.clone());
        build_epub(&meta, &chapter_contents, cover_img, &out_path).map_err(|e| {
            eprintln!("EPUB build failed: {e}");
            std::process::exit(1);
        });
        println!("Wrote {}", output);
    }
}
