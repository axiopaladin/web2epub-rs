#[cfg(test)]
use web2epub_core::clean_html;

#[test]
fn test_inline_span_whitespace_preserved() {
    let html = r#"<em>"I <span style="text-decoration:underline;">will</span> do this."</em>"#;
    let xhtml = clean_html(html);
    assert!(
        xhtml.contains("I <span") && xhtml.contains("</span> do"),
        "Whitespace around inline span was stripped: {xhtml}"
    );
}
