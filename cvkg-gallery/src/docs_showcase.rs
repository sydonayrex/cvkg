//! Documentation-only showcase for components that have an index entry but no
//! hand-built live preview yet. It reads the registry metadata for the
//! currently selected component.

use cvkg_core::layout::{LayoutCache, LayoutView, SizeProposal};
use cvkg_core::{Never, Rect, Renderer, Size, View};

/// Renders the name, category and description of one component.
#[derive(Clone)]
pub struct ComponentDocsShowcase {
    name: String,
}

impl ComponentDocsShowcase {
    /// Create a showcase for a component name.
    pub fn new(name: impl Into<String>) -> Self {
        Self { name: name.into() }
    }
}

impl View for ComponentDocsShowcase {
    type Body = Never;

    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "ComponentDocsShowcase");
        let meta = crate::state::Registry::find(&self.name);
        let (name, category, description) = match &meta {
            Some(meta) => (meta.name, meta.category, meta.description),
            None => (
                self.name.as_str(),
                "Components",
                "No description in source.",
            ),
        };
        renderer.draw_text_raw(
            name,
            rect.x + 16.0,
            rect.y + 30.0,
            22.0,
            [0.15, 0.15, 0.18, 1.0],
        );
        renderer.draw_text_raw(
            category,
            rect.x + 16.0,
            rect.y + 54.0,
            13.0,
            [0.45, 0.45, 0.5, 1.0],
        );
        renderer.draw_text_raw(
            description,
            rect.x + 16.0,
            rect.y + 82.0,
            14.0,
            [0.25, 0.25, 0.3, 1.0],
        );
        renderer.draw_text_raw(
            "No live preview for this component yet.",
            rect.x + 16.0,
            rect.y + 116.0,
            13.0,
            [0.55, 0.35, 0.2, 1.0],
        );
        renderer.pop_vnode();
    }

    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, _proposal: SizeProposal) -> Size {
        Size {
            width: 520.0,
            height: 220.0,
        }
    }
}

impl LayoutView for ComponentDocsShowcase {
    fn size_that_fits(
        &self,
        _proposal: SizeProposal,
        _subviews: &[&dyn LayoutView],
        _cache: &mut LayoutCache,
    ) -> Size {
        Size {
            width: 520.0,
            height: 220.0,
        }
    }

    fn place_subviews(
        &self,
        _bounds: Rect,
        _subviews: &mut [&mut dyn LayoutView],
        _cache: &mut LayoutCache,
    ) {
    }
}
