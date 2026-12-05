//! web2epub-cli: command-line entry point.

use web2epub_core::{
    ChapterContent, ChapterUrl, HttpClient, WebParser, build_epub, fetch_jpeg, guess_volumes,
};

mod cli_args;
mod macros;
mod sources;

use cli_args::CliOptions;
use sources::find_parser;

#[cfg(test)]
mod tests {
    mod source_polymorphism;
}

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

/// Builds the filename for a volume EPUB, including title when present.
fn build_vol_filename(base: &str, idx: usize, title: &str) -> String {
    let core = base.strip_suffix(".epub").unwrap_or(base);
    if !title.is_empty() {
        return format!(
            "{}_vol_{:02}_{}.epub",
            core,
            idx + 1,
            sanitize_filename(title)
        );
    }
    return format!("{}_vol_{:02}.epub", core, idx + 1);
}

#[tokio::main]
async fn main() {
    let argv: Vec<String> = std::env::args().collect();
    let opts: CliOptions = cli_args::parse_args(argv);

    let parser = find_parser(&opts.url).unwrap_or_else(|| {
        eprintln!("No supported parser for URL: {}", opts.url);
        std::process::exit(1);
    });

    // Fetch the fiction root page to get chapter list + metadata.
    // ghostwire handles Cloudflare anti-bot challenges automatically.
    let mut http = HttpClient::new();
    if opts.verbose {
        eprintln!("[fetch] root: {}", opts.url);
    }
    let html_str = match http.fetch_text_retry(&opts.url, 7, 250).await {
        Ok(text) => text,
        Err(e) => {
            eprintln!("Fetch failed: {e}");
            std::process::exit(1);
        }
    };
    let chapters = parser
        .get_chapter_urls(&html_str, &opts.url)
        .unwrap_or_else(|e| panic!("get_chapter_urls: {e}"));
    println!("Found {} chapters", chapters.len());

    if chapters.is_empty() {
        eprintln!("No chapters found. Try a fiction root URL, not a single chapter.");
        std::process::exit(1);
    }

    let mut meta = parser.extract_meta(&html_str, &opts.url);
    if opts.guess_volumes {
        meta.volumes = guess_volumes(&chapters)
    } else {
        meta.volumes = parser.get_volumes(&html_str);
    }
    let cover_url = parser.find_cover_url(&html_str, &opts.url);

    // Print metadata to update user on parsing progress
    println!("Title: {}", meta.title);
    println!("Author: {}", meta.author);
    if cover_url.is_some() {
        println!("Cover: {}", cover_url.as_ref().unwrap());
    }
    println!("Volumes: {}", meta.volumes.len());

    let base_title = sanitize_filename(&meta.title);
    let file_out = if !opts.output.is_empty() {
        if opts.output.ends_with(".epub") {
            opts.output
        } else {
            format!("{}.epub", opts.output)
        }
    } else if !base_title.is_empty() {
        format!("{}.epub", base_title)
    } else {
        "output.epub".to_string()
    };

    if opts.split_volumes && meta.volumes.len() > 1 {
        // Spawn one child per volume; each fetches its own chapters in parallel.
        let mut tasks: Vec<tokio::task::JoinHandle<()>> = Vec::with_capacity(meta.volumes.len());
        for vol in &meta.volumes {
            let vol_idx = vol.index;
            let vol_filename = build_vol_filename(&file_out, vol_idx, &vol.title);
            let vol_chapter_urls: Vec<ChapterUrl> = vol
                .indices
                .iter()
                .filter(|&i| *i < chapters.len())
                .map(|&i| chapters[i].clone())
                .collect::<Vec<ChapterUrl>>();
            let meta_clone = meta.clone();
            let t_url = opts.url.clone();
            let vol_cover_data: Option<(Vec<u8>, String)> = if vol.cover_url.is_some() {
                fetch_jpeg(&mut http, vol.cover_url.as_ref().unwrap()).await
            } else {
                // Fall back to overall story's cover image
                fetch_jpeg(&mut http, cover_url.as_ref().unwrap()).await
            };
            let task = tokio::spawn(async move {
                let t_parser = find_parser(&t_url).unwrap_or_else(|| {
                    eprintln!("No supported parser for URL: {}", t_url);
                    std::process::exit(1);
                });
                let mut http = HttpClient::new();
                let mut vol_chapters: Vec<ChapterContent> = Vec::new();
                for (ci, ch) in vol_chapter_urls.iter().enumerate() {
                    if opts.verbose {
                        eprintln!(
                            "[fetch] volume {} chapter {} ({})",
                            vol_idx + 1,
                            ci + 1,
                            ch.source_url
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
            if opts.verbose {
                eprintln!("[fetch] chapter {} ({})", i + 1, ch.source_url);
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
        let cover_img: Option<(Vec<u8>, String)> = if cover_url.is_some() {
            fetch_jpeg(&mut http, cover_url.unwrap()).await
        } else {
            None
        };
        let out_path: std::path::PathBuf = std::path::PathBuf::from(&file_out);
        build_epub(&meta, &chapter_contents, cover_img, &out_path).map_err(|e| {
            eprintln!("EPUB build failed: {e}");
            std::process::exit(1);
        });
        println!("Wrote {}", file_out);
    }
}
