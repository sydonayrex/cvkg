use cvkg_components::markdown::{MarkdownBlock, parse_markdown};

#[test]
fn parses_fence_heading_list_and_inline() {
    let src = "# Title\n\n- item\n- [x] done\n\n```rs\nfn main() {}\n```\n";
    let doc = parse_markdown(src);
    assert!(matches!(
        doc.blocks.first(),
        Some(MarkdownBlock::Heading { level: 1, .. })
    ));
    assert!(matches!(doc.blocks.get(1), Some(MarkdownBlock::List(_))));
    assert!(
        matches!(doc.blocks.get(2), Some(MarkdownBlock::CodeFence { lang, .. }) if lang == "rs")
    );
}
