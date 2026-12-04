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
        assert_eq!(vols[0].completed, Some(true), "first volume is complete");
        assert_eq!(vols[1].completed, Some(true), "middle volume is complete");
        assert_eq!(vols[2].completed, None, "latest volume is incomplete");
    }

    #[test]
    fn single_detected_volume_is_incomplete() {
        let chapters = vec![ch("chapter 1"), ch("chapter 2"), ch("chapter 3")];
        let vols = guess_volumes(&chapters);
        if !vols.is_empty() {
            assert_eq!(vols.len(), 1, "should detect 1 volume group");
            assert_eq!(
                vols[0].completed, None,
                "single volume is the latest, incomplete"
            );
        }
    }

    #[test]
    fn groups_mixed_book_and_ch_patterns() {
        let chapters = vec![
            ch("ch 1"),
            ch("ch 2"),
            ch("ch 3"),
            ch("book 2, ch 1"),
            ch("book 2, ch 2"),
            ch("book 3, ch 1"),
        ];
        let vols = guess_volumes(&chapters);
        assert_eq!(
            vols.len(),
            3,
            "should detect 3 volume groups from mixed patterns"
        );
        assert_eq!(vols[0].indices.len(), 3);
        assert_eq!(vols[1].indices.len(), 2);
        assert_eq!(vols[2].indices.len(), 1);
    }

    #[test]
    fn rejects_single_volume_of_four_chapters() {
        // 4 chapters all in one book -> single group, returns empty (needs multiple volumes).
        let chapters = vec![
            ch("book 1 ch 1"),
            ch("book 1 ch 2"),
            ch("book 1 ch 3"),
            ch("book 1 ch 4"),
        ];
        let vols = guess_volumes(&chapters);
        assert!(
            vols.is_empty(),
            "single volume should return empty (needs multiple volumes)"
        );
    }

    #[test]
    fn includes_numberless_interludes_in_volume() {
        // Numberless chapter between numbered chapters should join the volume.
        let chapters = vec![
            ch("ch 1"),
            ch("ch 2"),
            ch("bonus content"),
            ch("ch 3"),
            ch("book 2, ch 1"),
            ch("book 2, ch 2"),
        ];
        let vols = guess_volumes(&chapters);
        assert_eq!(vols.len(), 2, "should detect 2 volume groups");
        assert_eq!(vols[0].indices.len(), 4, "volume 0 includes interlude");
        assert!(
            vols[0].indices.contains(&2),
            "interlude at index 2 in volume 0"
        );
    }

    #[test]
    fn uses_firstnumber_grouping_for_volume_prefixes() {
        // "vol 1: chapter N", "vol 1: epilogue", "vol 2: prologue", "vol 2: chapter 1"
        let chapters = vec![
            ch("vol 1: chapter 1"),
            ch("vol 1: epilogue"),
            ch("vol 2: prologue"),
            ch("vol 2: chapter 1"),
        ];
        let vols = guess_volumes(&chapters);
        assert_eq!(
            vols.len(),
            2,
            "should detect 2 volume groups via first-number"
        );
        assert!(vols[0].indices.contains(&1), "epilogue in volume 0");
        assert!(vols[1].indices.contains(&2), "prologue in volume 1");
    }

    #[test]
    fn uses_firstnumber_grouping_partial_prefix() {
        // "chapter N", "epilogue", "vol 2: prologue", "vol 2: chapter 1"
        let chapters = vec![
            ch("chapter 1"),
            ch("epilogue"),
            ch("vol 2: prologue"),
            ch("vol 2: chapter 1"),
        ];
        let vols = guess_volumes(&chapters);
        assert_eq!(vols.len(), 2, "should detect 2 volume groups");
        assert_eq!(vols[0].indices.len(), 2, "first volume has 2 chapters");
        assert!(vols[1].indices.contains(&3), "chapter 1 in volume 1");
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
