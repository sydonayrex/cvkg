//! Inline citation / source chip with a focusable preview popover.
//!
//! A `CitationChip` sits baseline-aligned inside prose, shows a compact label
//! and source path, and reveals a preview of the source and an optional excerpt
//! when active or clicked. Broken references carry an explicit `"!"` prefix and
//! muted tint so they never rely on color alone. [`CitationChip::preview_popover`]
//! exposes the composable [`Popover`] form for hosts that want glassmorphic
//! floating chrome; [`View::render`] draws an opaque themed preview card using
//! `draw_text_raw` so positioning stays exact under every renderer, including
//! `SoftwareRenderer` (whose `push_vnode` accumulates translation).

use crate::ide_extras::interaction::{read_bool, register_focus_gate, write_bool};
use crate::ide_project_panel::truncate_text;
use crate::popover::{Popover, PopoverPosition};
use crate::theme;
use cvkg_core::{AriaProperties, AriaRole, Event, Never, Rect, Renderer, View};
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

/// Inline source reference chip.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CitationChip {
    /// Short inline prefix such as `"[1]"`.
    pub label: String,
    /// Source path or document identifier.
    pub source: String,
    /// Optional excerpt shown inside the preview popover.
    pub preview: Option<String>,
    /// Force the preview popover open.
    pub is_active: bool,
    /// Mark the referenced source as missing or unresolvable.
    pub is_broken: bool,
}

impl CitationChip {
    /// Construct a chip with a numeric/label prefix and source.
    pub fn new(label: impl Into<String>, source: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            source: source.into(),
            preview: None,
            is_active: false,
            is_broken: false,
        }
    }

    /// Attach an optional preview excerpt.
    pub fn preview(mut self, preview: impl Into<String>) -> Self {
        self.preview = Some(preview.into());
        self
    }

    /// Set the forced-active state.
    pub fn active(mut self, active: bool) -> Self {
        self.is_active = active;
        self
    }

    /// Mark this source as broken.
    pub fn broken(mut self, broken: bool) -> Self {
        self.is_broken = broken;
        self
    }

    /// Build the composable [`Popover`] equivalent of this chip's preview.
    ///
    /// Hosts rendering through a full VDOM stack can use this directly; the
    /// built-in [`View`] implementation renders a translation-invariant card.
    pub fn preview_popover(&self) -> Popover<crate::Text, crate::Text> {
        let body = match &self.preview {
            Some(p) => format!("{}\n{}", self.source, p),
            None => self.source.clone(),
        };
        Popover::new(crate::Text::new(&self.label), crate::Text::new(body))
            .position(PopoverPosition::Bottom)
            .open(self.is_active)
    }

    /// Stable state key derived from label, source, and preview so chips with
    /// different excerpts never share hover/focus/click state.
    pub fn state_key(&self) -> u64 {
        let mut hasher = DefaultHasher::new();
        self.label.hash(&mut hasher);
        self.source.hash(&mut hasher);
        self.preview.hash(&mut hasher);
        hasher.finish()
    }

    /// Read the interactive open state from system component state.
    fn open_state(&self) -> bool {
        read_bool(self.state_key())
    }

    /// Hover state key, distinct from the click-toggled open state.
    fn hover_state_key(&self) -> u64 {
        let mut h = DefaultHasher::new();
        "citation_hover".hash(&mut h);
        self.state_key().hash(&mut h);
        h.finish()
    }

    /// Focus state key used by the keyboard gate.
    fn focus_state_key(&self) -> u64 {
        let mut h = DefaultHasher::new();
        "citation_focus".hash(&mut h);
        self.state_key().hash(&mut h);
        h.finish()
    }

    /// True when the preview popover should be visible.
    ///
    /// Focus enables the keyboard gate; hover and Enter/Space toggle the
    /// preview so keyboard activation visibly changes `aria-expanded`.
    fn is_expanded(&self) -> bool {
        self.is_active || self.open_state() || read_bool(self.hover_state_key())
    }
}

impl View for CitationChip {
    type Body = Never;

    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn aria_properties(&self) -> Option<AriaProperties> {
        let label = if self.is_broken {
            format!("{} broken source {}", self.label, self.source)
        } else {
            format!("{} source {}", self.label, self.source)
        };
        Some(AriaProperties::new(AriaRole::Button, label).expanded(self.is_expanded()))
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        let chip_rect = Rect::new(rect.x, rect.y, rect.width.min(260.0), 24.0);
        let accent = if self.is_broken {
            theme::error_color()
        } else {
            theme::accent()
        };
        let text_color = theme::text();
        let chip_bg = if self.is_broken {
            theme::with_alpha(theme::error_color(), 0.10)
        } else {
            theme::with_alpha(theme::accent(), 0.10)
        };
        let border = if self.is_expanded() {
            accent
        } else {
            theme::border_strong()
        };

        let world_origin = renderer.current_translation();
        renderer.push_clip_rect(rect);
        renderer.fill_rect(chip_rect, chip_bg);
        renderer.draw_line(
            chip_rect.x,
            chip_rect.y + chip_rect.height - 1.0,
            chip_rect.x + chip_rect.width,
            chip_rect.y + chip_rect.height - 1.0,
            border,
            1.0,
        );
        // Baseline-aligned to 14px body text: 12px chip glyphs sit +3px lower.
        let prefix = if self.is_broken {
            "!"
        } else {
            self.label.as_str()
        };
        renderer.draw_text_raw(prefix, chip_rect.x + 6.0, chip_rect.y + 5.0, 12.0, accent);
        let source = truncate_text(&self.source, 26);
        renderer.draw_text_raw(
            &source,
            chip_rect.x + 34.0,
            chip_rect.y + 5.0,
            12.0,
            text_color,
        );

        let key = self.state_key();
        let hover_key = self.hover_state_key();
        let focus_key = self.focus_state_key();
        let tr = chip_rect.offset(world_origin.x, world_origin.y);
        register_focus_gate(renderer, focus_key, rect);
        renderer.register_handler(
            "pointerenter",
            Arc::new(move |event: Event| {
                if matches!(event, Event::PointerEnter) {
                    write_bool(hover_key, true);
                }
            }),
        );
        renderer.register_handler(
            "pointerleave",
            Arc::new(move |event: Event| {
                if matches!(event, Event::PointerLeave) {
                    write_bool(hover_key, false);
                }
            }),
        );
        renderer.register_handler(
            "pointerclick",
            Arc::new(move |event: Event| {
                if let Event::PointerClick { x, y, .. } = event
                    && tr.contains(x, y)
                {
                    crate::ide_extras::interaction::toggle_bool(key);
                }
            }),
        );
        renderer.register_handler(
            "keydown",
            Arc::new(move |event: Event| {
                if read_bool(focus_key)
                    && let Event::KeyDown { key: k, .. } = event
                    && (k == "Enter" || k == " " || k == "Space")
                {
                    crate::ide_extras::interaction::toggle_bool(key);
                }
            }),
        );

        let show_preview = self.is_expanded();
        if show_preview && rect.height > 32.0 {
            let preview_y = chip_rect.y + chip_rect.height + 8.0;
            let preview_rect = Rect::new(
                rect.x + 4.0,
                preview_y,
                (rect.width - 8.0).min(300.0),
                (rect.y + rect.height - preview_y - 4.0).clamp(0.0, 100.0),
            );
            if preview_rect.height > 20.0 {
                renderer.fill_rect(preview_rect, theme::surface_elevated());
                renderer.draw_line(
                    preview_rect.x,
                    preview_rect.y,
                    preview_rect.x + preview_rect.width,
                    preview_rect.y,
                    accent,
                    1.0,
                );
                let max_chars = ((preview_rect.width - 24.0) / 7.2).max(1.0) as usize;
                renderer.draw_text_raw(
                    &truncate_text(&self.source, max_chars),
                    preview_rect.x + 10.0,
                    preview_rect.y + 18.0,
                    12.0,
                    accent,
                );
                if let Some(p) = &self.preview {
                    renderer.draw_text_raw(
                        &truncate_text(p, max_chars),
                        preview_rect.x + 10.0,
                        preview_rect.y + 38.0,
                        12.0,
                        text_color,
                    );
                }
            }
        }
        renderer.pop_clip_rect();
    }
}
