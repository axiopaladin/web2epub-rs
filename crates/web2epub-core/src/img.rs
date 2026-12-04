use crate::HttpClient;
use image::{ImageFormat, ImageReader};

/// Fetch cover bytes from a cover URL, if present, validating and converting to JPEG.
pub async fn fetch_jpeg(
    http: &mut HttpClient,
    cover_url: impl Into<String>,
) -> Option<(Vec<u8>, String)> {
    let url = cover_url.into();
    match http.fetch_image(&url).await {
        Ok((data, mime)) => {
            return to_jpeg(&data, &mime);
        }
        Err(e) => {
            eprintln!("Failed to fetch image ({}): {}", url, e);
            return None;
        }
    }
}

/// Validate bytes and convert to JPEG. Returns (jpeg_bytes, "image/jpeg") or None.
fn to_jpeg(data: &[u8], mime: &str) -> Option<(Vec<u8>, String)> {
    let cursor = std::io::Cursor::new(data.to_vec());
    let reader = match mime.trim() {
        "image/avif" => ImageReader::with_format(cursor, ImageFormat::Avif),
        "image/bmp" => ImageReader::with_format(cursor, ImageFormat::Bmp),
        "image/gif" => ImageReader::with_format(cursor, ImageFormat::Gif),
        "image/png" => ImageReader::with_format(cursor, ImageFormat::Png),
        "image/tiff" => ImageReader::with_format(cursor, ImageFormat::Tiff),
        "image/webp" => ImageReader::with_format(cursor, ImageFormat::WebP),
        // If already jpeg, return as-is
        "image/jpeg" | "image/jpg" => return Some((data.to_vec(), "image/jpeg".to_string())),
        // Try to guess format if mimetype isn't clear
        _ => {
            let try_reader = ImageReader::new(cursor).with_guessed_format();
            if try_reader.is_err() {
                eprintln!("Failed to read image: io error");
                return None;
            }
            try_reader.unwrap()
        }
    };
    let img = reader.decode();
    if img.is_err() {
        eprintln!("Failed to decode image: {}", img.unwrap_err());
        return None;
    }
    let decoded = img.unwrap();
    let mut tmp = Vec::<u8>::new();
    if decoded
        .write_to(std::io::Cursor::new(&mut tmp), ImageFormat::Jpeg)
        .is_err()
    {
        return None;
    }
    return Some((tmp, "image/jpeg".to_string()));
}
