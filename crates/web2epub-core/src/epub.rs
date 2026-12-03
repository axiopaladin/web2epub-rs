//! EPUB assembly wrapper around epub-builder.

use crate::parser::{ChapterContent, EpubMetaInfo};
use epub_builder::{EpubBuilder, EpubContent, ReferenceType, ZipLibrary};

/// Assemble chapters + metadata into an EPUB file.
pub fn build_epub(
    meta: &EpubMetaInfo,
    chapters: &[ChapterContent],
    cover_image: Option<(Vec<u8>, String)>,
    output: &std::path::PathBuf,
) -> Result<(), String> {
    let zip_res = ZipLibrary::new();
    let zip: ZipLibrary = match zip_res {
        Ok(z) => z,
        Err(e) => return Err(e.to_string()),
    };
    let builder_res = EpubBuilder::new(zip);
    let mut epub: EpubBuilder<ZipLibrary> = match builder_res {
        Ok(e) => e,
        Err(e) => return Err(e.to_string()),
    };

    // Set Epub metadata (key/value pairs)
    let meta_pairs: Vec<(&str, &str)> = vec![
        ("author", &meta.author),
        ("title", &meta.title),
        ("lang", &meta.language),
        ("generator", "web2epub-rs"),
        ("subject", &meta.subject),
        ("description", &meta.description),
    ];
    if meta.author.is_empty() || meta.title.is_empty() {
        return Err("Metadata must include `author` and `title` keywords!".to_string());
    }
    for (k, v) in meta_pairs {
        if v.is_empty() {
            continue;
        } else if let Err(e) = epub.metadata(k, v) {
            return Err(e.to_string());
        }
    }

    let cover_xhtml: String;
    if cover_image.is_some() {
        let (img, mime) = cover_image.unwrap();
        let ext = match mime.as_str() {
            "image/png" => "png",
            "image/jpg" => "jpg",
            "image/jpeg" => "jpg",
            "image/webp" => "webp",
            "image/gif" => "gif",
            _ => "jpg",
        };
        let path = format!("cover.{ext}");
        match epub.add_cover_image(&path, img.as_slice(), mime) {
            Ok(_) => {
                cover_xhtml = format!(
                    "<?xml version=\"1.0\" encoding=\"UTF-8\"?><html xmlns=\"http://www.w3.org/1999/xhtml\"><head><title>Cover</title></head><body><img src={}></body></html>",
                    path
                );
                println!(
                    "Successfully inserted cover image ({} kB)",
                    img.len() / 1024
                )
            }
            Err(e) => return Err(e.to_string()),
        }
    } else {
        cover_xhtml = r#"<?xml version="1.0" encoding="UTF-8"?><html xmlns="http://www.w3.org/1999/xhtml"><head><title>Cover</title></head><body></body></html>"#.to_string();
    }

    // Cover page
    if let Err(e) = epub.add_content(
        EpubContent::new("cover.xhtml", cover_xhtml.as_bytes())
            .title("Cover")
            .reftype(ReferenceType::Cover),
    ) {
        return Err(e.to_string());
    }

    // Title page
    let title_xhtml = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?><html xmlns="http://www.w3.org/1999/xhtml"><head><title>{}</title></head><body><h1>{}</h1></body></html>"#,
        meta.title, meta.title
    );
    if let Err(e) = epub.add_content(
        EpubContent::new("title.xhtml", title_xhtml.as_bytes())
            .title("Title")
            .reftype(ReferenceType::TitlePage),
    ) {
        return Err(e.to_string());
    }

    let mut chapter_index = 1usize;
    if meta.volumes.len() <= 1 {
        for chapter in chapters {
            let filename = format!("chapter_{:04}.xhtml", chapter_index);
            chapter_index += 1;
            if let Err(e) = epub.add_content(
                EpubContent::new(&filename, chapter.html.as_bytes())
                    .title(&chapter.title)
                    .reftype(ReferenceType::Text),
            ) {
                return Err(e.to_string());
            }
        }
    } else {
        // Insert a volume separator before the first chapter of each volume.
        let mut next_volume = 0usize;
        for (ch_idx, chapter) in chapters.iter().enumerate() {
            if next_volume < meta.volumes.len()
                && !meta.volumes[next_volume].indices.is_empty()
                && meta.volumes[next_volume].indices[0] == ch_idx
            {
                let vol = &meta.volumes[next_volume];
                let vol_xhtml = format!(
                    r#"<?xml version="1.0" encoding="UTF-8"?><html xmlns="http://www.w3.org/1999/xhtml"><head><title>Volume {}</title></head><body><h1>{}</h1></body></html>"#,
                    vol.index + 1,
                    vol.title
                );
                let vol_filename = format!("volume_{:04}.xhtml", chapter_index);
                chapter_index += 1;
                if let Err(e) = epub.add_content(
                    EpubContent::new(&vol_filename, vol_xhtml.as_bytes())
                        .title(&format!("Volume {}: {}", vol.index + 1, vol.title))
                        .reftype(ReferenceType::Text),
                ) {
                    return Err(e.to_string());
                }
                next_volume += 1;
            }
            let filename = format!("chapter_{:04}.xhtml", chapter_index);
            chapter_index += 1;
            if let Err(e) = epub.add_content(
                EpubContent::new(&filename, chapter.html.as_bytes())
                    .title(&chapter.title)
                    .reftype(ReferenceType::Text),
            ) {
                return Err(e.to_string());
            }
        }
    }

    epub.inline_toc();

    let mut file = std::fs::File::create(output).map_err(|e| e.to_string())?;
    return epub.generate(&mut file).map_err(|e| e.to_string());
}
