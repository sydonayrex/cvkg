//! Hero component for landing pages.
//!
//! A compound component combining VStack with title text, subtitle, and CTA button.

use crate::theme;
use cvkg_core::{AriaProperties, AriaRole, Event, Never, Rect, Renderer, View};
use std::sync::Arc;

/// Hero section for landing pages with title, subtitle, and call-to-action.
///
/// ## Accessibility
/// - Role: `region` with `aria-label="Hero"`
/// - Keyboard: Tab to focus CTA button
/// - Focus: children receive focus as normal
/// - ARIA: `aria-label` from title, `aria-describedby` from subtitle
pub struct Hero {
    title: String,
    subtitle: String,
    cta_text: String,
    on_cta: Option<Arc<dyn Fn() + Send + Sync>>,
}

impl Hero {
    /// Create a new Hero component.
    pub fn new(title: impl Into<String>, subtitle: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            subtitle: subtitle.into(),
            cta_text: "Get Started".to_string(),
            on_cta: None,
        }
    }

    /// Set the CTA button text.
    pub fn cta_text(mut self, text: impl Into<String>) -> Self {
        self.cta_text = text.into();
        self
    }

    /// Set the CTA click handler.
    pub fn on_cta(mut self, callback: impl Fn() + Send + Sync + 'static) -> Self {
        self.on_cta = Some(Arc::new(callback));
        self
    }
}

impl View for Hero {
    type Body = Never;

    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "Hero");
        let world_origin = renderer.current_translation();
        // Background
        renderer.fill_rect(rect, theme::surface());

        // Title
        let title_font = 36.0;
        let (title_w, _title_h) = renderer.measure_text(&self.title, title_font);
        renderer.draw_text_raw(
            &self.title,
            rect.x + (rect.width - title_w) / 2.0,
            rect.y + 60.0,
            title_font,
            theme::text(),
        );

        // Subtitle
        let subtitle_font = 18.0;
        let (subtitle_w, _subtitle_h) = renderer.measure_text(&self.subtitle, subtitle_font);
        renderer.draw_text_raw(
            &self.subtitle,
            rect.x + (rect.width - subtitle_w) / 2.0,
            rect.y + 110.0,
            subtitle_font,
            theme::text_muted(),
        );

        // CTA button with explicit pointer/keyboard activation.
        let (cta_w, _) = renderer.measure_text(&self.cta_text, 15.0);
        let btn_w = (cta_w + 36.0).max(120.0);
        let btn_h = 40.0;
        let btn = Rect::new(
            rect.x + (rect.width - btn_w) / 2.0,
            rect.y + 150.0,
            btn_w,
            btn_h,
        );
        renderer.fill_rounded_rect(btn, 8.0, theme::button_primary_bg());
        renderer.stroke_rounded_rect(btn, 8.0, theme::focus_ring(), 1.0);
        let (label_w, _) = renderer.measure_text(&self.cta_text, 15.0);
        renderer.draw_text_raw(
            &self.cta_text,
            btn.x + (btn.width - label_w) / 2.0,
            btn.y + 11.0,
            15.0,
            theme::text(),
        );

        if let Some(on_cta) = self.on_cta.as_ref().map(Arc::clone) {
            let btn_hit = btn.offset(world_origin.x, world_origin.y);
            renderer.register_handler(
                "pointerdown",
                Arc::new(move |e| {
                    if let Event::PointerDown { x, y, .. } = e
                        && x >= btn_hit.x
                        && x <= btn_hit.x + btn_hit.width
                        && y >= btn_hit.y
                        && y <= btn_hit.y + btn_hit.height
                    {
                        on_cta();
                    }
                }),
            );
        }
        if let Some(on_cta) = self.on_cta.as_ref().map(Arc::clone) {
            renderer.register_handler(
                "keydown",
                Arc::new(move |e| {
                    if matches!(e, Event::KeyDown { key, .. } if key == "Enter" || key == " ") {
                        on_cta();
                    }
                }),
            );
        }

        renderer.pop_vnode();
    }

    fn aria_properties(&self) -> Option<AriaProperties> {
        Some(AriaProperties::new(AriaRole::Region, "Hero").description(self.subtitle.clone()))
    }
}
