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

use cvkg_components::code_block_view::CodeBlockView;
use cvkg_components::highlight::{HighlightProvider, HighlightRole};

struct K;
impl HighlightProvider for K {
    fn spans(&self, _: &str) -> Vec<(usize, usize, HighlightRole)> {
        vec![(0, 2, HighlightRole::Keyword)]
    }
}

#[test]
fn code_block_view_builds() {
    let v = CodeBlockView::new("fn x() {}", Some("rs")).with_provider(std::sync::Arc::new(K));
    assert_eq!(v.language_label(), "rs");
    assert_eq!(v.code(), "fn x() {}");
}
