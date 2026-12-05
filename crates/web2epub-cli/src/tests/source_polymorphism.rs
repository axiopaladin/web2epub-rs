/// Tests for macro-defined Source enum and its implementations.
use crate::sources::{Source, find_parser};

#[test]
fn finds_royalroad_parser() {
    assert_eq!(
        find_parser("https://royalroadl.com/f/123"),
        Some(Source::RoyalRoad)
    );
    assert_eq!(
        find_parser("https://www.royalroad.com/fiction/37532/dandelion"),
        Some(Source::RoyalRoad)
    );
}

#[test]
fn finds_fanficnet_parser() {
    assert_eq!(
        find_parser("https://m.fanfiction.net/s/123/"),
        Some(Source::FanficNet)
    );
    assert_eq!(
        find_parser("https://www.fanfiction.net/s/14090432/2"),
        Some(Source::FanficNet)
    );
}

#[test]
fn returns_none_for_unknown_host() {
    assert_eq!(find_parser("https://unknown.example.com/story/1/"), None);
}
