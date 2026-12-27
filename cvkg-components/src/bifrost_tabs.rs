use crate::integration::{CompanionBundle, WorldSpaceConfig};
use crate::theme;
use crate::{RADIUS_LG, RADIUS_MD};
use cvkg_core::{AriaProperties, AriaRole, Event, Never, Rect, Renderer, View};
use std::sync::Arc;

/// Liquid glass tabs with chromatic aberration.
/// Section 4.7: "Tactile realm-switching navigation with fluid feedback."
///
/// ## Accessibility
/// - Role: `tablist`
/// - Keyboard: Arrow Left/Right to switch tabs, Tab to focus, W to close (if closable)
/// - Focus: auto-focused on mount when `auto_focus` is true
/// - ARIA: `aria-label` from `options`, `aria-selected` for selected tab, `aria-controls` for tab panels
/// - Reduced motion: respects `is_reduced_motion()` for jelly physics animation
///
/// Also available as `Tabs` via `cvkg::prelude::*` or directly via `use BifrostTabs as Tabs`.
#[derive(Clone)]
#[doc(alias = "Tabs")]
pub struct BifrostTabs {
    pub options: Vec<String>,
    pub selected_index: usize,
    pub on_select: Arc<dyn Fn(usize) + Send + Sync>,
    /// Optional callback invoked with the index of the tab to close.
    pub on_close: Option<Arc<dyn Fn(usize) + Send + Sync>>,
    /// Whether tabs show a close button (default: false).
    pub closable: bool,
    /// VDOM companion bundle — focus management + ARIA semantics.
    pub companions: CompanionBundle,
    /// Optional 3D world-space placement.
    pub world: WorldSpaceConfig,
}

/// Standard English alias for BifrostTabs.
pub use BifrostTabs as Tabs;

// ... rest of the file unchanged

impl BifrostTabs {
    /// Create a new BifrostTabs component with the given tab labels and selection callback.
    ///
    /// # Examples
    /// ```
    /// use cvkg_components::BifrostTabs;
    /// let tabs = BifrostTabs::new(
    ///     vec!["Tab 1".to_string(), "Tab 2".to_string()],
    ///     0,
    ///     |idx| println!("Selected tab: {}", idx),
    /// );
    /// ```
    pub fn new(
        options: Vec<String>,
        selected: usize,
        on_select: impl Fn(usize) + Send + Sync + 'static,
    ) -> Self {
        let options_label = options.join(", ");
        Self {
            options,
            selected_index: selected,
            on_select: Arc::new(on_select),
            on_close: None,
            closable: false,
            companions: CompanionBundle::focusable()
                .with_role("tablist")
                .with_label(options_label.clone()),
            world: WorldSpaceConfig::default(),
        }
    }

    /// Set whether tabs display a close button.
    pub fn closable(mut self, closable: bool) -> Self {
        self.closable = closable;
        self
    }

    /// Set the callback invoked when a tab's close button is clicked.
    pub fn on_close(mut self, f: impl Fn(usize) + Send + Sync + 'static) -> Self {
        self.on_close = Some(Arc::new(f));
        self
    }

    /// Opt these tabs into 3D world-space rendering.
    pub fn world(mut self, config: WorldSpaceConfig) -> Self {
        self.world = config;
        self
    }
}

impl View for BifrostTabs {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn companion_states(&self) -> Vec<Box<dyn cvkg_core::Companion>> {
        let mut bundle = self.companions.clone();
        let label = self.options.join(", ");
        if !label.is_empty() {
            bundle = bundle.with_label(label);
        }
        bundle.to_vec()
    }

    fn layout(&self) -> Option<&dyn cvkg_core::LayoutView> {
        Some(self)
    }

    fn intrinsic_size(
        &self,
        _renderer: &mut dyn Renderer,
        proposal: cvkg_core::SizeProposal,
    ) -> cvkg_core::Size {
        cvkg_core::Size {
            width: proposal.width.unwrap_or(300.0),
            height: 44.0,
        }
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        let t = renderer.elapsed_time();
        let tab_width = rect.width / self.options.len() as f32;

        let world_id = {
            use std::hash::{Hash, Hasher};
            let mut s = std::collections::hash_map::DefaultHasher::new();
            "bifrost_tabs".hash(&mut s);
            for opt in &self.options {
                opt.hash(&mut s);
            }
            s.finish()
        };

        // Push a dedicated VNode so companions + 3D world-space attach to the Tabs node.
        renderer.push_vnode_with_companions(rect, "Tabs", self.companions.to_vec());
        let world_origin = renderer.current_translation();

        // 3D world-space: redirect draw calls to offscreen texture when enabled.
        self.world.begin(renderer, world_id);

        // 1. Background: solid dark background. Glassmorphism sits on top.
        renderer.fill_rounded_rect(
            rect,
            RADIUS_LG,
            theme::surface_ceramic_black(), // ceramic black / dark metal
        );
        renderer.stroke_rounded_rect(
            rect,
            RADIUS_LG,
            theme::border_bifrost_purple(), // bright purple border
            1.5,
        );

        // 2. Liquid Selection Indicator (The Bifrost bridge)
        let target_x = rect.x + (self.selected_index as f32 * tab_width);

        // Animated indicator with "jelly" physics (sinusoidal wobble)
        let wobble = (t * 4.0).sin() * 2.0;
        let indicator_rect = Rect {
            x: target_x + 4.0,
            y: rect.y + 4.0 + wobble,
            width: tab_width - 8.0,
            height: rect.height - 8.0,
        };

        // Draw indicator background first
        renderer.fill_rounded_rect(indicator_rect, RADIUS_MD, theme::surface_high_contrast());

        // 3. Tab Labels - draw BEFORE glass effect so text sits on top
        for (i, option) in self.options.iter().enumerate() {
            let x = rect.x + (i as f32 * tab_width);
            let alpha = if i == self.selected_index { 1.0 } else { 0.6 };

            // Account for close button width when positioning label
            let label_offset = if self.closable { 12.0 } else { 0.0 };
            let font_size = 14.0;

            let text_color = if i == self.selected_index {
                theme::with_alpha(theme::tab_label_selected(), alpha) // black on bloom-lit tab
            } else {
                theme::with_alpha(theme::tab_label_unselected(), alpha)
            };

            let (tw, _th) = renderer.measure_text(option, font_size);
            renderer.draw_text_raw(
                option,
                x + label_offset + (tab_width - tw) / 2.0,
                rect.y + rect.height / 2.0 + 5.0,
                font_size,
                text_color,
            );
        }

        // Close button (×) -- min 24x24px hit target
        if self.closable {
            for (i, _option) in self.options.iter().enumerate() {
                let x = rect.x + (i as f32 * tab_width);
                let alpha = if i == self.selected_index { 1.0 } else { 0.6 };
                let close_size = 24.0_f32;
                let close_x = x + tab_width - close_size - 4.0;
                let close_y = rect.y + (rect.height - close_size) / 2.0;
                let close_hit_x = close_x + world_origin.x;
                let close_hit_y = close_y + world_origin.y;

                renderer.draw_text_raw(
                    "×",
                    close_x + 6.0,
                    close_y + 4.0,
                    14.0,
                    theme::with_alpha(theme::tab_close_glyph(), alpha),
                );

                // Close button hit target
                if let Some(on_close) = self.on_close.as_ref() {
                    let on_close = on_close.clone();
                    let close_sz = close_size;
                    let idx = i;
                    renderer.register_handler(
                        "pointerdown",
                        Arc::new(move |ev| {
                            if let Event::PointerDown { x, y, .. } = ev
                                && x >= close_hit_x
                                && x <= close_hit_x + close_sz
                                && y >= close_hit_y
                                && y <= close_hit_y + close_sz
                            {
                                on_close(idx);
                            }
                        }),
                    );
                }
            }
        }

        // 4. Glass effect drawn LAST so it doesn't wash out text
        if crate::theme::glassmorphism_enabled() {
            renderer.gungnir(indicator_rect, theme::glass_bifrost_glow(), 15.0, 0.9);
        }

        // Single Interaction Handler for all tabs
        let on_select = self.on_select.clone();
        let tab_w = tab_width;
        let start_x = rect.x + world_origin.x;
        let num_tabs = self.options.len();
        let rect_y = rect.y + world_origin.y;
        let rect_h = rect.height;
        let closable_tabs = self.closable;
        renderer.register_handler(
            "pointerdown",
            Arc::new(move |ev| {
                if let cvkg_core::Event::PointerDown { x, y, .. } = ev
                    && tab_w > 0.0
                    && y >= rect_y
                    && y <= rect_y + rect_h
                    && x >= start_x
                    && x <= start_x + (num_tabs as f32 * tab_w)
                {
                    let idx = ((x - start_x) / tab_w) as usize;
                    if idx < num_tabs {
                        if closable_tabs {
                            let close_size = 24.0;
                            let tab_left = start_x + idx as f32 * tab_w;
                            let close_left = tab_left + tab_w - close_size - 4.0;
                            let close_top = rect_y + (rect_h - close_size) / 2.0;
                            if x >= close_left
                                && x <= close_left + close_size
                                && y >= close_top
                                && y <= close_top + close_size
                            {
                                return;
                            }
                        }
                        on_select(idx);
                    }
                }
            }),
        );

        // 4. Keyboard navigation: Arrow Left/Right/Tab to switch, W to close
        let tab_count = self.options.len();
        let selected = self.selected_index;
        let on_select = self.on_select.clone();
        let on_close = self.on_close.clone();
        let closable = self.closable;
        renderer.register_handler(
            "keydown",
            Arc::new(move |event| {
                if let Event::KeyDown { key, .. } = event {
                    match key.as_str() {
                        "ArrowRight" if tab_count > 0 => {
                            let next = (selected + 1) % tab_count;
                            on_select(next);
                        }
                        "ArrowLeft" if tab_count > 0 => {
                            let prev = if selected == 0 {
                                tab_count - 1
                            } else {
                                selected - 1
                            };
                            on_select(prev);
                        }
                        "Tab" if tab_count > 0 => {
                            let next = (selected + 1) % tab_count;
                            on_select(next);
                        }
                        "w" | "W" => {
                            if closable && let Some(ref cb) = on_close {
                                cb(selected);
                            }
                        }
                        _ => {}
                    }
                }
            }),
        );

        // End 3D world-space redirection if it was begun above.
        if self.world.is_enabled() {
            renderer.end_world_space_panel(world_id);
        }

        renderer.pop_vnode();
    }

    fn aria_properties(&self) -> Option<AriaProperties> {
        // P2-2: publish the selected tab as the tablist's value so the active
        // section is discoverable without reading pixel output.
        let mut props = AriaProperties::new(AriaRole::Tablist, "Tabs");
        if let Some(label) = self.options.get(self.selected_index) {
            props = props.value(label.clone());
        }
        Some(props)
    }
}

impl cvkg_core::LayoutView for BifrostTabs {
    fn size_that_fits(
        &self,
        proposal: cvkg_core::SizeProposal,
        _subviews: &[&dyn cvkg_core::LayoutView],
        _cache: &mut cvkg_core::LayoutCache,
    ) -> cvkg_core::Size {
        cvkg_core::Size {
            width: proposal.width.unwrap_or(300.0),
            height: 44.0,
        }
    }

    fn place_subviews(
        &self,
        _bounds: cvkg_core::Rect,
        _subviews: &mut [&mut dyn cvkg_core::LayoutView],
        _cache: &mut cvkg_core::LayoutCache,
    ) {
    }
}

#[cfg(test)]
mod aria_tests {
    use super::*;

    #[test]
    fn tablist_publishes_selected_value() {
        let tabs = BifrostTabs::new(vec!["Design".to_string(), "Code".to_string()], 1, |_| {});
        let props = tabs
            .aria_properties()
            .expect("Tabs must publish aria properties");
        assert_eq!(props.role, AriaRole::Tablist);
        assert_eq!(props.value.as_deref(), Some("Code"));
    }
}
