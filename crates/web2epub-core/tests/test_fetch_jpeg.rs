#[cfg(test)]
mod tests {
    use web2epub_core::{HttpClient, fetch_jpeg};

    #[tokio::test]
    async fn fetches_ffn_image_as_jpeg() {
        let mut http = HttpClient::new();
        let result = fetch_jpeg(&mut http, "https://www.fanfiction.net/image/5147431/180/").await;
        assert!(
            result.is_some(),
            "fetch_jpeg should return Some for FFN image endpoint"
        );
        let (bytes, mime) = result.unwrap();
        assert_eq!(mime, "image/jpeg", "FFN should serve jpeg when webp is excluded from Accept");
        assert!(!bytes.is_empty(), "jpeg bytes should not be empty");
    }
}
