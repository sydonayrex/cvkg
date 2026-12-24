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

#[test]
fn fenced_code_block_present_after_paragraph() {
    let doc = parse_markdown("before\n\n```txt\nhello\n```\n\nafter\n");
    assert!(doc.blocks.iter().any(|b| matches!(b, cvkg_components::markdown::MarkdownBlock::CodeFence{ lang, code } if lang == "txt" && code.contains("hello"))));
    assert!(
        doc.blocks
            .iter()
            .any(|b| matches!(b, cvkg_components::markdown::MarkdownBlock::Paragraph(_)))
    );
}

#[test]
fn parses_task_list_state_and_inline_code() {
    let src = "- [x] done\n- [ ] todo\n\n`code` and [link](https://example.com)\n";
    let doc = parse_markdown(src);
    match &doc.blocks[0] {
        cvkg_components::markdown::MarkdownBlock::List(list) => {
            assert_eq!(list.items.len(), 2);
            assert_eq!(list.items[0].checked, Some(true));
            assert_eq!(list.items[1].checked, Some(false));
        }
        _ => panic!("expected list"),
    }
    match &doc.blocks[1] {
        cvkg_components::markdown::MarkdownBlock::Paragraph(inlines) => {
            assert!(
                inlines.iter().any(
                    |i| matches!(i, cvkg_components::markdown::Inline::Code(c) if c == "code")
                )
            );
            assert!(inlines.iter().any(|i| matches!(i, cvkg_components::markdown::Inline::Link { url, .. } if url == "https://example.com")));
        }
        _ => panic!("expected paragraph"),
    }
}
