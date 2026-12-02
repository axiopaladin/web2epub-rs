#[cfg(test)]
mod tests {
    use web2epub_core::{ChapterUrl, guess_volumes};

    fn ch(title: &str) -> ChapterUrl {
        ChapterUrl {
            source_url: format!("https://x/{title}"),
            title: title.to_string(),
        }
    }

    #[test]
    fn detects_volumes_when_number_increments_rarely() {
        let chapters = vec![
            ch("book 1 ch 1"),
            ch("book 1 ch 2"),
            ch("book 1 ch 3"),
            ch("book 2 ch 1"),
            ch("book 2 ch 2"),
            ch("book 3 ch 1"),
        ];
        let vols = guess_volumes(&chapters);
        assert_eq!(vols.len(), 3, "should detect 3 volume groups");
        assert_eq!(vols[0].indices.len(), 3);
        assert_eq!(vols[2].indices.len(), 1);
    }

    #[test]
    fn rejects_chapter_numbers_that_increment_every_time() {
        let chapters = vec![
            ch("chapter 1"),
            ch("chapter 2"),
            ch("chapter 3"),
            ch("chapter 4"),
            ch("chapter 5"),
        ];
        let vols = guess_volumes(&chapters);
        assert!(
            vols.is_empty(),
            "chapter numbers incrementing every time should yield no volumes"
        );
    }

    #[test]
    fn returns_empty_for_short_lists() {
        let chapters = vec![ch("book 1 ch 1"), ch("book 1 ch 2")];
        let vols = guess_volumes(&chapters);
        assert!(vols.is_empty());
    }
}
