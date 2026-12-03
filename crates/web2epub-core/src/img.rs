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
    let reader = if mime.contains("webp") {
        ImageReader::with_format(cursor, ImageFormat::WebP)
    } else {
        ImageReader::new(cursor)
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
