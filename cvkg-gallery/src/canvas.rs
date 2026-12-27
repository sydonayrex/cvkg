//! Canvas — live component preview area with real showcase implementations.

use crate::inspector::{InspectorOverlay, inspect_view};
use crate::state::{GalleryState, Registry};
use cvkg_core::{AnyView, Rect, Renderer, Size, SizeProposal, View};
use std::sync::Arc;

/// Render a child component inside a positioned VNode slot with a zero-origin
/// local rect. Showcases use this for hand-positioned previews so the node's
/// world bounds match the pixels regardless of the child's VNode strategy.
fn render_slot<V: View>(renderer: &mut dyn Renderer, rect: Rect, view: V) {
    renderer.push_vnode(rect, "ShowcaseSlot");
    view.render(
        renderer,
        Rect {
            x: 0.0,
            y: 0.0,
            width: rect.width,
            height: rect.height,
        },
    );
    renderer.pop_vnode();
}

/// Canvas for rendering the selected component.
#[derive(Clone)]
pub struct GalleryCanvas {
    _state: crate::state::GalleryStateHandle,
}

impl GalleryCanvas {
    pub fn new(state: crate::state::GalleryStateHandle) -> Self {
        Self { _state: state }
    }

    fn get_current_showcase(&self) -> Option<AnyView> {
        let state = GalleryState::frame_snapshot();
        let name = state.selected_component.as_ref()?;
        Registry::find(name).map(|meta| (meta.factory)(&state))
    }
}

impl View for GalleryCanvas {
    type Body = cvkg_core::Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        let showcase = self.get_current_showcase();
        let frame_state = GalleryState::frame_snapshot();
        let scale = frame_state.scale.factor();
        let bg = frame_state.canvas_bg;

        // Apply theme background
        let bg_color = match bg {
            crate::state::CanvasBackground::Light => [0.98, 0.98, 0.98, 1.0],
            crate::state::CanvasBackground::Dark => [0.15, 0.15, 0.15, 1.0],
            crate::state::CanvasBackground::Checkered => [0.9, 0.9, 0.9, 1.0],
            crate::state::CanvasBackground::Transparent => [0.0, 0.0, 0.0, 0.0],
        };
        renderer.fill_rect(rect, bg_color);

        // Draw checkered pattern if selected
        if matches!(bg, crate::state::CanvasBackground::Checkered) {
            let square = 20.0;
            for x in (rect.x as i32..(rect.x + rect.width) as i32).step_by(square as usize * 2) {
                for y in (rect.y as i32..(rect.y + rect.height) as i32).step_by(square as usize * 2)
                {
                    let alt = ((x / square as i32) + (y / square as i32)) % 2 == 0;
                    let color = if alt {
                        [0.95, 0.95, 0.95, 1.0]
                    } else {
                        [0.85, 0.85, 0.85, 1.0]
                    };
                    let sq_rect = Rect {
                        x: x as f32,
                        y: y as f32,
                        width: square,
                        height: square,
                    };
                    renderer.fill_rect(sq_rect, color);
                }
            }
        }

        // Render the showcase component if available
        if let Some(showcase) = showcase {
            // Apply scale transform using push_transform
            if scale != 1.0 {
                let cx = rect.x + rect.width / 2.0;
                let cy = rect.y + rect.height / 2.0;
                renderer.push_transform([cx, cy], [scale, scale], 0.0);
            }

            // Center the showcase in the canvas
            let available_width = rect.width * 0.8;
            let preview_width = frame_state.viewport.width().min(available_width);
            let showcase_size = showcase.intrinsic_size(
                renderer,
                cvkg_core::SizeProposal {
                    width: Some(preview_width),
                    height: Some(rect.height * 0.8),
                },
            );
            let showcase_rect = Rect {
                x: rect.x + (rect.width - showcase_size.width) / 2.0,
                y: rect.y + (rect.height - showcase_size.height) / 2.0,
                width: showcase_size.width,
                height: showcase_size.height,
            };
            // Render the showcase through a positioned slot and hand it a
            // zero-origin local rect. Components draw in local coordinates
            // while the slot's VNode translation places the frame on screen,
            // keeping visual bounds and VDOM hit boxes aligned.
            renderer.push_vnode(showcase_rect, "GalleryShowcase");
            showcase.render(
                renderer,
                Rect {
                    x: 0.0,
                    y: 0.0,
                    width: showcase_size.width,
                    height: showcase_size.height,
                },
            );
            renderer.pop_vnode();

            if frame_state.inspector_visible {
                let nodes = inspect_view(&showcase, rect);
                let overlay_rect = Rect::new(
                    rect.x + rect.width - 260.0,
                    rect.y + 8.0,
                    250.0,
                    (nodes.len() * 16 + 16) as f32,
                );
                InspectorOverlay::new(nodes).render(renderer, overlay_rect);
            }

            if scale != 1.0 {
                renderer.pop_transform();
            }
        } else {
            // Empty state — no component selected.
            // WHY local coordinates: push_vnode(rect) shifts renderer_translation by
            // (rect.x, rect.y). Drawing with rect.x+... would double-offset the text.
            // Use local origin (0,0) inside the vnode so final screen pos = rect.x + local_x.
            renderer.push_vnode(rect, "GalleryCanvas");
            let msg = "Select a component from the sidebar";
            let msg_w = renderer.measure_text(msg, 16.0).0;
            renderer.draw_text_raw(
                msg,
                (rect.width - msg_w) / 2.0,
                rect.height / 2.0,
                16.0,
                [0.5, 0.5, 0.5, 1.0],
            );
            renderer.pop_vnode();
        }
    }

    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, proposal: SizeProposal) -> Size {
        Size {
            width: proposal.width.unwrap_or(800.0),
            height: proposal.height.unwrap_or(600.0),
        }
    }
}

impl cvkg_core::layout::LayoutView for GalleryCanvas {
    fn size_that_fits(
        &self,
        proposal: SizeProposal,
        _subviews: &[&dyn cvkg_core::layout::LayoutView],
        _cache: &mut cvkg_core::layout::LayoutCache,
    ) -> Size {
        Size {
            width: proposal.width.unwrap_or(800.0),
            height: proposal.height.unwrap_or(600.0),
        }
    }

    fn place_subviews(
        &self,
        _bounds: Rect,
        _subviews: &mut [&mut dyn cvkg_core::layout::LayoutView],
        _cache: &mut cvkg_core::layout::LayoutCache,
    ) {
        // Leaf view
    }
}

/// Toolbar at the top of the canvas.
#[derive(Clone)]
pub struct CanvasToolbar {
    state: crate::state::GalleryStateHandle,
    _on_theme_change: Arc<dyn Fn(crate::state::GalleryTheme) + Send + Sync>,
    _on_scale_change: Arc<dyn Fn(crate::state::ViewportScale) + Send + Sync>,
    _on_bg_change: Arc<dyn Fn(crate::state::CanvasBackground) + Send + Sync>,
    _on_viewport_change: Arc<dyn Fn(crate::state::ViewportPreset) + Send + Sync>,
}

impl CanvasToolbar {
    pub fn new(
        state: crate::state::GalleryStateHandle,
        on_theme_change: impl Fn(crate::state::GalleryTheme) + Send + Sync + 'static,
        on_scale_change: impl Fn(crate::state::ViewportScale) + Send + Sync + 'static,
        on_bg_change: impl Fn(crate::state::CanvasBackground) + Send + Sync + 'static,
        on_viewport_change: impl Fn(crate::state::ViewportPreset) + Send + Sync + 'static,
    ) -> Self {
        Self {
            state,
            _on_theme_change: Arc::new(on_theme_change),
            _on_scale_change: Arc::new(on_scale_change),
            _on_bg_change: Arc::new(on_bg_change),
            _on_viewport_change: Arc::new(on_viewport_change),
        }
    }
}

impl View for CanvasToolbar {
    type Body = cvkg_core::Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        let state = self.state.lock();
        let theme = state.theme;
        let scale = state.scale;
        let bg = state.canvas_bg;
        let viewport = state.viewport;
        drop(state);

        // Toolbar background
        renderer.fill_rect(rect, [0.95, 0.95, 0.95, 0.8]);
        renderer.draw_line(
            rect.x,
            rect.y + rect.height,
            rect.x + rect.width,
            rect.y + rect.height,
            [0.7, 0.7, 0.7, 1.0],
            1.0,
        );

        let y = rect.y + 6.0;
        let segment_height = 32.0;
        let mut x = rect.x + 16.0;
        let spacing = 12.0;
        let right_reserved = 160.0 + 32.0; // Cmd+K hint + screenshot btn

        // Calculate available width for 4 segments dynamically
        let total_padding_and_spacing = 32.0 + (3.0 * spacing) + right_reserved;
        let available = rect.width - total_padding_and_spacing;
        let segment_width = (available / 4.0).clamp(120.0, 220.0);

        // Theme selector - using SegmentedControl
        let theme_labels = ["Light", "Dark", "High Contrast"];
        let theme_options = theme_labels
            .iter()
            .map(|s| s.to_string())
            .collect::<Vec<_>>();
        let theme_idx = match theme {
            crate::state::GalleryTheme::Light => 0,
            crate::state::GalleryTheme::Dark => 1,
            crate::state::GalleryTheme::HighContrast => 2,
        };
        let theme_rect = Rect {
            x,
            y,
            width: segment_width,
            height: segment_height,
        };
        let state_clone = self.state.clone();
        let theme_segmented = cvkg_components::SegmentedControl::new(theme_options, theme_idx)
            .style(cvkg_components::interactive::hrungnirsegmented::SegmentedStyle::Capsule)
            .on_select(move |idx| {
                let mut state = state_clone.lock();
                state.theme = match idx {
                    0 => crate::state::GalleryTheme::Light,
                    1 => crate::state::GalleryTheme::Dark,
                    _ => crate::state::GalleryTheme::HighContrast,
                };
            });
        render_slot(renderer, theme_rect, theme_segmented);
        x += theme_rect.width + spacing;

        // Scale selector - using SegmentedControl
        let scale_labels: Vec<String> = crate::state::ViewportScale::ALL
            .iter()
            .map(|s| format!("{}%", *s as u32))
            .collect();
        let scale_idx = crate::state::ViewportScale::ALL
            .iter()
            .position(|s| *s == scale)
            .unwrap_or(2);
        let scale_rect = Rect {
            x,
            y,
            width: segment_width,
            height: segment_height,
        };
        let state_clone = self.state.clone();
        let scale_segmented = cvkg_components::SegmentedControl::new(scale_labels, scale_idx)
            .style(cvkg_components::interactive::hrungnirsegmented::SegmentedStyle::Capsule)
            .on_select(move |idx| {
                if let Some(new_scale) = crate::state::ViewportScale::ALL.get(idx) {
                    let mut state = state_clone.lock();
                    state.scale = *new_scale;
                }
            });
        render_slot(renderer, scale_rect, scale_segmented);
        x += scale_rect.width + spacing;

        // Background selector - using SegmentedControl
        let bg_labels = ["Light", "Dark", "Checkered", "Transparent"];
        let bg_idx = match bg {
            crate::state::CanvasBackground::Light => 0,
            crate::state::CanvasBackground::Dark => 1,
            crate::state::CanvasBackground::Checkered => 2,
            crate::state::CanvasBackground::Transparent => 3,
        };
        let bg_rect = Rect {
            x,
            y,
            width: segment_width,
            height: segment_height,
        };
        let bg_options = bg_labels.iter().map(|s| s.to_string()).collect();
        let state_clone = self.state.clone();
        let bg_segmented = cvkg_components::SegmentedControl::new(bg_options, bg_idx)
            .style(cvkg_components::interactive::hrungnirsegmented::SegmentedStyle::Capsule)
            .on_select(move |idx| {
                let mut state = state_clone.lock();
                state.canvas_bg = match idx {
                    0 => crate::state::CanvasBackground::Light,
                    1 => crate::state::CanvasBackground::Dark,
                    2 => crate::state::CanvasBackground::Checkered,
                    _ => crate::state::CanvasBackground::Transparent,
                };
            });
        render_slot(renderer, bg_rect, bg_segmented);
        x += bg_rect.width + spacing;

        // Viewport preset selector - using SegmentedControl
        let viewport_labels: Vec<String> = crate::state::ViewportPreset::ALL
            .iter()
            .map(|p| p.label().to_string())
            .collect();
        let viewport_idx = crate::state::ViewportPreset::ALL
            .iter()
            .position(|p| *p == viewport)
            .unwrap_or(0);
        let viewport_rect = Rect {
            x,
            y,
            width: segment_width,
            height: segment_height,
        };
        let viewport_options = viewport_labels.iter().map(|s| s.to_string()).collect();
        let state_clone = self.state.clone();
        let viewport_segmented =
            cvkg_components::SegmentedControl::new(viewport_options, viewport_idx)
                .style(cvkg_components::interactive::hrungnirsegmented::SegmentedStyle::Capsule)
                .on_select(move |idx| {
                    if let Some(new_viewport) = crate::state::ViewportPreset::ALL.get(idx) {
                        let mut state = state_clone.lock();
                        state.viewport = *new_viewport;
                    }
                });
        render_slot(renderer, viewport_rect, viewport_segmented);
        // Spotlight hint
        renderer.draw_text_raw(
            "Cmd+K to search",
            rect.x + rect.width - 160.0,
            rect.y + 10.0,
            12.0,
            [0.5, 0.5, 0.5, 1.0],
        );

        // Screenshot export button
        let screenshot_rect = Rect {
            x: rect.x + rect.width - 40.0,
            y: rect.y + 6.0,
            width: 32.0,
            height: 32.0,
        };
        let screenshot_btn = cvkg_components::Button::new("📷", || {
            eprintln!("Screenshot capture requested");
        })
        .variant(cvkg_components::ButtonVariant::Ghost)
        .frame(Some(32.0), Some(32.0));
        render_slot(renderer, screenshot_rect, screenshot_btn);
    }

    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, proposal: SizeProposal) -> Size {
        Size {
            width: proposal.width.unwrap_or(800.0),
            height: 44.0,
        }
    }
}

impl cvkg_core::layout::LayoutView for CanvasToolbar {
    fn size_that_fits(
        &self,
        proposal: SizeProposal,
        _subviews: &[&dyn cvkg_core::layout::LayoutView],
        _cache: &mut cvkg_core::layout::LayoutCache,
    ) -> Size {
        Size {
            width: proposal.width.unwrap_or(800.0),
            height: 44.0,
        }
    }

    fn place_subviews(
        &self,
        _bounds: Rect,
        _subviews: &mut [&mut dyn cvkg_core::layout::LayoutView],
        _cache: &mut cvkg_core::layout::LayoutCache,
    ) {
        // Leaf
    }
}

/// Button showcase implementation
#[derive(Clone)]
pub struct ButtonShowcase;

impl View for ButtonShowcase {
    type Body = cvkg_core::Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "ButtonShowcase");

        // Title
        renderer.draw_text_raw(
            "Button Variants",
            rect.x + 16.0,
            rect.y + 24.0,
            18.0,
            [0.2, 0.2, 0.2, 1.0],
        );

        let variants = [
            (
                "Primary",
                cvkg_components::Button::new("Primary Button", || {}),
            ),
            (
                "Secondary",
                cvkg_components::Button::new("Secondary Button", || {})
                    .variant(cvkg_components::ButtonVariant::Secondary),
            ),
            (
                "Destructive",
                cvkg_components::Button::new("Delete", || {})
                    .variant(cvkg_components::ButtonVariant::Destructive),
            ),
            (
                "Ghost",
                cvkg_components::Button::new("Ghost Button", || {})
                    .variant(cvkg_components::ButtonVariant::Ghost),
            ),
            (
                "Disabled",
                cvkg_components::Button::new("Disabled", || {}).disabled(true),
            ),
        ];

        let mut y = rect.y + 60.0;
        for (label, btn) in variants {
            renderer.draw_text_raw(label, rect.x + 16.0, y - 24.0, 12.0, [0.5, 0.5, 0.5, 1.0]);
            let btn_rect = Rect {
                x: rect.x + 16.0,
                y,
                width: 180.0,
                height: 38.0,
            };
            render_slot(renderer, btn_rect, btn);
            y += 50.0;
        }

        // Button sizes section
        y += 10.0;
        renderer.draw_text_raw("Button Sizes", rect.x + 16.0, y, 16.0, [0.2, 0.2, 0.2, 1.0]);
        y += 30.0;

        let sizes = [
            (
                "Small",
                cvkg_components::Button::new("Small", || {})
                    .size(cvkg_components::ButtonSize::Small),
            ),
            (
                "Default",
                cvkg_components::Button::new("Default", || {})
                    .size(cvkg_components::ButtonSize::Default),
            ),
            (
                "Large",
                cvkg_components::Button::new("Large", || {})
                    .size(cvkg_components::ButtonSize::Large),
            ),
        ];

        for (label, btn) in sizes {
            renderer.draw_text_raw(label, rect.x + 16.0, y - 24.0, 12.0, [0.5, 0.5, 0.5, 1.0]);
            let btn_rect = Rect {
                x: rect.x + 16.0,
                y,
                width: 180.0,
                height: 38.0,
            };
            render_slot(renderer, btn_rect, btn);
            y += 50.0;
        }

        // Loading state
        y += 10.0;
        renderer.draw_text_raw(
            "Loading State",
            rect.x + 16.0,
            y,
            16.0,
            [0.2, 0.2, 0.2, 1.0],
        );
        y += 30.0;

        let loading_btn = cvkg_components::Button::new("Loading...", || {}).loading(true);
        let btn_rect = Rect {
            x: rect.x + 16.0,
            y,
            width: 180.0,
            height: 38.0,
        };
        render_slot(renderer, btn_rect, loading_btn);

        renderer.pop_vnode();
    }

    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, _proposal: SizeProposal) -> Size {
        Size {
            width: 400.0,
            height: 350.0,
        }
    }
}

impl cvkg_core::layout::LayoutView for ButtonShowcase {
    fn size_that_fits(
        &self,
        _proposal: SizeProposal,
        _subviews: &[&dyn cvkg_core::layout::LayoutView],
        _cache: &mut cvkg_core::layout::LayoutCache,
    ) -> Size {
        Size {
            width: 400.0,
            height: 350.0,
        }
    }
    fn place_subviews(
        &self,
        _bounds: Rect,
        _subviews: &mut [&mut dyn cvkg_core::layout::LayoutView],
        _cache: &mut cvkg_core::layout::LayoutCache,
    ) {
    }
}

/// Checkbox showcase
#[derive(Clone)]
pub struct CheckboxShowcase;

impl View for CheckboxShowcase {
    type Body = cvkg_core::Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "CheckboxShowcase");
        renderer.draw_text_raw(
            "Checkbox States",
            rect.x + 16.0,
            rect.y + 24.0,
            18.0,
            [0.2, 0.2, 0.2, 1.0],
        );

        let checks = [
            ("Unchecked", false, false),
            ("Checked", true, false),
            ("Indeterminate", false, true),
        ];

        let mut y = rect.y + 50.0;
        for (label, checked, indeterminate) in checks {
            renderer.draw_text_raw(label, rect.x + 16.0, y + 4.0, 14.0, [0.3, 0.3, 0.3, 1.0]);
            let chk_rect = Rect {
                x: rect.x + 16.0,
                y,
                width: 22.0,
                height: 22.0,
            };
            let chk = cvkg_components::Checkbox::new(checked, |_| {}).label(label);
            if indeterminate { /* would need indeterminate variant */ }
            render_slot(renderer, chk_rect, chk);
            y += 35.0;
        }

        renderer.pop_vnode();
    }

    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, _proposal: SizeProposal) -> Size {
        Size {
            width: 400.0,
            height: 200.0,
        }
    }
}

impl cvkg_core::layout::LayoutView for CheckboxShowcase {
    fn size_that_fits(
        &self,
        _proposal: SizeProposal,
        _subviews: &[&dyn cvkg_core::layout::LayoutView],
        _cache: &mut cvkg_core::layout::LayoutCache,
    ) -> Size {
        Size {
            width: 400.0,
            height: 200.0,
        }
    }
    fn place_subviews(
        &self,
        _bounds: Rect,
        _subviews: &mut [&mut dyn cvkg_core::layout::LayoutView],
        _cache: &mut cvkg_core::layout::LayoutCache,
    ) {
    }
}

/// Input showcase
#[derive(Clone)]
pub struct InputShowcase;

impl View for InputShowcase {
    type Body = cvkg_core::Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "InputShowcase");
        renderer.draw_text_raw(
            "Text Input Variants",
            rect.x + 16.0,
            rect.y + 24.0,
            18.0,
            [0.2, 0.2, 0.2, 1.0],
        );

        let variants = [
            ("Default", cvkg_components::Input::new("Placeholder")),
            ("With Value", cvkg_components::Input::new("Hello World")),
            (
                "Disabled",
                cvkg_components::Input::new("Disabled input").focused(false),
            ),
        ];

        let mut y = rect.y + 50.0;
        for (label, input) in variants {
            renderer.draw_text_raw(label, rect.x + 16.0, y - 24.0, 12.0, [0.5, 0.5, 0.5, 1.0]);
            let input_rect = Rect {
                x: rect.x + 16.0,
                y,
                width: 280.0,
                height: 38.0,
            };
            render_slot(renderer, input_rect, input);
            y += 50.0;
        }

        renderer.pop_vnode();
    }

    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, _proposal: SizeProposal) -> Size {
        Size {
            width: 400.0,
            height: 250.0,
        }
    }
}

impl cvkg_core::layout::LayoutView for InputShowcase {
    fn size_that_fits(
        &self,
        _proposal: SizeProposal,
        _subviews: &[&dyn cvkg_core::layout::LayoutView],
        _cache: &mut cvkg_core::layout::LayoutCache,
    ) -> Size {
        Size {
            width: 400.0,
            height: 250.0,
        }
    }
    fn place_subviews(
        &self,
        _bounds: Rect,
        _subviews: &mut [&mut dyn cvkg_core::layout::LayoutView],
        _cache: &mut cvkg_core::layout::LayoutCache,
    ) {
    }
}

/// Select showcase
#[derive(Clone)]
pub struct SelectShowcase;

impl View for SelectShowcase {
    type Body = cvkg_core::Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "SelectShowcase");
        renderer.draw_text_raw(
            "Dropdown Select",
            rect.x + 16.0,
            rect.y + 24.0,
            18.0,
            [0.2, 0.2, 0.2, 1.0],
        );

        let select = cvkg_components::Select::new("Choose an option")
            .option("Option 1", 0)
            .option("Option 2", 1)
            .option("Option 3", 2)
            .selected(0)
            .frame(Some(200.0), Some(38.0));
        let select_rect = Rect {
            x: rect.x + 16.0,
            y: rect.y + 50.0,
            width: 200.0,
            height: 38.0,
        };
        render_slot(renderer, select_rect, select);

        renderer.pop_vnode();
    }

    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, _proposal: SizeProposal) -> Size {
        Size {
            width: 300.0,
            height: 150.0,
        }
    }
}

impl cvkg_core::layout::LayoutView for SelectShowcase {
    fn size_that_fits(
        &self,
        _proposal: SizeProposal,
        _subviews: &[&dyn cvkg_core::layout::LayoutView],
        _cache: &mut cvkg_core::layout::LayoutCache,
    ) -> Size {
        Size {
            width: 300.0,
            height: 150.0,
        }
    }
    fn place_subviews(
        &self,
        _bounds: Rect,
        _subviews: &mut [&mut dyn cvkg_core::layout::LayoutView],
        _cache: &mut cvkg_core::layout::LayoutCache,
    ) {
    }
}

/// Toggle showcase
#[derive(Clone)]
pub struct ToggleShowcase;

impl View for ToggleShowcase {
    type Body = cvkg_core::Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "ToggleShowcase");
        renderer.draw_text_raw(
            "Toggle Switches",
            rect.x + 16.0,
            rect.y + 24.0,
            18.0,
            [0.2, 0.2, 0.2, 1.0],
        );

        let toggles = [
            ("Off", false),
            ("On", true),
            ("Disabled Off", false),
            ("Disabled On", true),
        ];

        let mut y = rect.y + 50.0;
        for (label, state) in toggles {
            renderer.draw_text_raw(label, rect.x + 16.0, y + 4.0, 14.0, [0.3, 0.3, 0.3, 1.0]);
            let toggle = cvkg_components::Toggle::new(label, state, |_| {});
            let toggle_rect = Rect {
                x: rect.x + 16.0,
                y,
                width: 200.0,
                height: 30.0,
            };
            render_slot(renderer, toggle_rect, toggle);
            y += 40.0;
        }

        renderer.pop_vnode();
    }

    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, _proposal: SizeProposal) -> Size {
        Size {
            width: 400.0,
            height: 250.0,
        }
    }
}

impl cvkg_core::layout::LayoutView for ToggleShowcase {
    fn size_that_fits(
        &self,
        _proposal: SizeProposal,
        _subviews: &[&dyn cvkg_core::layout::LayoutView],
        _cache: &mut cvkg_core::layout::LayoutCache,
    ) -> Size {
        Size {
            width: 400.0,
            height: 250.0,
        }
    }
    fn place_subviews(
        &self,
        _bounds: Rect,
        _subviews: &mut [&mut dyn cvkg_core::layout::LayoutView],
        _cache: &mut cvkg_core::layout::LayoutCache,
    ) {
    }
}

/// Slider showcase
#[derive(Clone)]
pub struct SliderShowcase;

impl View for SliderShowcase {
    type Body = cvkg_core::Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "SliderShowcase");
        renderer.draw_text_raw(
            "Range Sliders",
            rect.x + 16.0,
            rect.y + 24.0,
            18.0,
            [0.2, 0.2, 0.2, 1.0],
        );

        let sliders = [
            ("Default (0-1)", 0.0..=1.0, 0.5),
            ("Percentage (0-100)", 0.0..=100.0, 50.0),
            ("Disabled", 0.0..=100.0, 75.0),
        ];

        let mut y = rect.y + 50.0;
        for (label, range, value) in sliders {
            renderer.draw_text_raw(label, rect.x + 16.0, y - 24.0, 12.0, [0.5, 0.5, 0.5, 1.0]);
            let slider =
                cvkg_components::Slider::new(value, range, |_| {}).frame(Some(280.0), Some(38.0));
            let slider_rect = Rect {
                x: rect.x + 16.0,
                y,
                width: 280.0,
                height: 38.0,
            };
            render_slot(renderer, slider_rect, slider);
            y += 50.0;
        }

        renderer.pop_vnode();
    }

    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, _proposal: SizeProposal) -> Size {
        Size {
            width: 400.0,
            height: 250.0,
        }
    }
}

impl cvkg_core::layout::LayoutView for SliderShowcase {
    fn size_that_fits(
        &self,
        _proposal: SizeProposal,
        _subviews: &[&dyn cvkg_core::layout::LayoutView],
        _cache: &mut cvkg_core::layout::LayoutCache,
    ) -> Size {
        Size {
            width: 400.0,
            height: 250.0,
        }
    }
    fn place_subviews(
        &self,
        _bounds: Rect,
        _subviews: &mut [&mut dyn cvkg_core::layout::LayoutView],
        _cache: &mut cvkg_core::layout::LayoutCache,
    ) {
    }
}

/// DatePicker showcase
#[derive(Clone)]
pub struct DatePickerShowcase;

impl View for DatePickerShowcase {
    type Body = cvkg_core::Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "DatePickerShowcase");
        let child_rect = Rect::new(24.0, 24.0, 320.0, 340.0);
        render_slot(
            renderer,
            child_rect,
            cvkg_components::DatePicker::new(|_y, _m, _d| {}),
        );
        renderer.pop_vnode();
    }

    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, _proposal: SizeProposal) -> Size {
        Size {
            width: 400.0,
            height: 200.0,
        }
    }
}

impl cvkg_core::layout::LayoutView for DatePickerShowcase {
    fn size_that_fits(
        &self,
        _proposal: SizeProposal,
        _subviews: &[&dyn cvkg_core::layout::LayoutView],
        _cache: &mut cvkg_core::layout::LayoutCache,
    ) -> Size {
        Size {
            width: 400.0,
            height: 200.0,
        }
    }
    fn place_subviews(
        &self,
        _bounds: Rect,
        _subviews: &mut [&mut dyn cvkg_core::layout::LayoutView],
        _cache: &mut cvkg_core::layout::LayoutCache,
    ) {
    }
}

/// SearchField showcase
#[derive(Clone)]
pub struct SearchFieldShowcase;

impl View for SearchFieldShowcase {
    type Body = cvkg_core::Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "SearchFieldShowcase");
        let child_rect = Rect::new(24.0, 24.0, 360.0, 48.0);
        render_slot(renderer, child_rect, cvkg_components::SearchField::new());
        renderer.pop_vnode();
    }

    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, _proposal: SizeProposal) -> Size {
        Size {
            width: 400.0,
            height: 150.0,
        }
    }
}

impl cvkg_core::layout::LayoutView for SearchFieldShowcase {
    fn size_that_fits(
        &self,
        _proposal: SizeProposal,
        _subviews: &[&dyn cvkg_core::layout::LayoutView],
        _cache: &mut cvkg_core::layout::LayoutCache,
    ) -> Size {
        Size {
            width: 400.0,
            height: 150.0,
        }
    }
    fn place_subviews(
        &self,
        _bounds: Rect,
        _subviews: &mut [&mut dyn cvkg_core::layout::LayoutView],
        _cache: &mut cvkg_core::layout::LayoutCache,
    ) {
    }
}

/// Dialog showcase
#[derive(Clone)]
pub struct DialogShowcase;

impl View for DialogShowcase {
    type Body = cvkg_core::Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "DialogShowcase");
        let child_rect = Rect::new(0.0, 0.0, rect.width, rect.height);
        render_slot(
            renderer,
            child_rect,
            cvkg_components::Dialog::new(cvkg_components::Text::new("Dialog body").erase())
                .presented(true)
                .title("Modal Dialog"),
        );
        renderer.pop_vnode();
    }

    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, _proposal: SizeProposal) -> Size {
        Size {
            width: 400.0,
            height: 150.0,
        }
    }
}

impl cvkg_core::layout::LayoutView for DialogShowcase {
    fn size_that_fits(
        &self,
        _proposal: SizeProposal,
        _subviews: &[&dyn cvkg_core::layout::LayoutView],
        _cache: &mut cvkg_core::layout::LayoutCache,
    ) -> Size {
        Size {
            width: 400.0,
            height: 150.0,
        }
    }
    fn place_subviews(
        &self,
        _bounds: Rect,
        _subviews: &mut [&mut dyn cvkg_core::layout::LayoutView],
        _cache: &mut cvkg_core::layout::LayoutCache,
    ) {
    }
}

/// Popover showcase
#[derive(Clone)]
pub struct PopoverShowcase;

impl View for PopoverShowcase {
    type Body = cvkg_core::Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "PopoverShowcase");
        let child_rect = Rect::new(24.0, 24.0, 480.0, 300.0);
        render_slot(
            renderer,
            child_rect,
            cvkg_components::Popover::new(
                cvkg_components::Button::new("Open", || {}),
                cvkg_components::Text::new("Popover content"),
            )
            .open(true),
        );
        renderer.pop_vnode();
    }

    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, _proposal: SizeProposal) -> Size {
        Size {
            width: 400.0,
            height: 150.0,
        }
    }
}

impl cvkg_core::layout::LayoutView for PopoverShowcase {
    fn size_that_fits(
        &self,
        _proposal: SizeProposal,
        _subviews: &[&dyn cvkg_core::layout::LayoutView],
        _cache: &mut cvkg_core::layout::LayoutCache,
    ) -> Size {
        Size {
            width: 400.0,
            height: 150.0,
        }
    }
    fn place_subviews(
        &self,
        _bounds: Rect,
        _subviews: &mut [&mut dyn cvkg_core::layout::LayoutView],
        _cache: &mut cvkg_core::layout::LayoutCache,
    ) {
    }
}

/// Tooltip showcase
#[derive(Clone)]
pub struct TooltipShowcase;

impl View for TooltipShowcase {
    type Body = cvkg_core::Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "TooltipShowcase");
        let child_rect = Rect::new(24.0, 24.0, 240.0, 64.0);
        render_slot(
            renderer,
            child_rect,
            cvkg_components::Tooltip::new(
                cvkg_components::Button::new("Hover", || {}).erase(),
                "Helpful tooltip",
            )
            .visible(true),
        );
        renderer.pop_vnode();
    }

    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, _proposal: SizeProposal) -> Size {
        Size {
            width: 400.0,
            height: 150.0,
        }
    }
}

impl cvkg_core::layout::LayoutView for TooltipShowcase {
    fn size_that_fits(
        &self,
        _proposal: SizeProposal,
        _subviews: &[&dyn cvkg_core::layout::LayoutView],
        _cache: &mut cvkg_core::layout::LayoutCache,
    ) -> Size {
        Size {
            width: 400.0,
            height: 150.0,
        }
    }
    fn place_subviews(
        &self,
        _bounds: Rect,
        _subviews: &mut [&mut dyn cvkg_core::layout::LayoutView],
        _cache: &mut cvkg_core::layout::LayoutCache,
    ) {
    }
}

/// ContextMenu showcase
#[derive(Clone)]
pub struct ContextMenuShowcase;

impl View for ContextMenuShowcase {
    type Body = cvkg_core::Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "ContextMenuShowcase");
        let child_rect = Rect::new(24.0, 24.0, 320.0, 240.0);
        render_slot(
            renderer,
            child_rect,
            cvkg_components::ContextMenu::new(vec![
                cvkg_components::ContextMenuItem::new("Open"),
                cvkg_components::ContextMenuItem::new("Copy"),
            ]),
        );
        renderer.pop_vnode();
    }

    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, _proposal: SizeProposal) -> Size {
        Size {
            width: 400.0,
            height: 150.0,
        }
    }
}

impl cvkg_core::layout::LayoutView for ContextMenuShowcase {
    fn size_that_fits(
        &self,
        _proposal: SizeProposal,
        _subviews: &[&dyn cvkg_core::layout::LayoutView],
        _cache: &mut cvkg_core::layout::LayoutCache,
    ) -> Size {
        Size {
            width: 400.0,
            height: 150.0,
        }
    }
    fn place_subviews(
        &self,
        _bounds: Rect,
        _subviews: &mut [&mut dyn cvkg_core::layout::LayoutView],
        _cache: &mut cvkg_core::layout::LayoutCache,
    ) {
    }
}

/// VStack showcase
#[derive(Clone)]
pub struct VStackShowcase;

impl View for VStackShowcase {
    type Body = cvkg_core::Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "VStackShowcase");
        let child_rect = Rect::new(0.0, 0.0, rect.width, rect.height);
        render_slot(
            renderer,
            child_rect,
            cvkg_components::VStack::new(16.0)
                .child(cvkg_components::Text::new("First").font_size(32.0))
                .child(cvkg_components::Text::new("Second").font_size(32.0))
                .child(cvkg_components::Text::new("Third").font_size(32.0)),
        );
        renderer.pop_vnode();
    }

    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, _proposal: SizeProposal) -> Size {
        Size {
            width: 400.0,
            height: 150.0,
        }
    }
}

impl cvkg_core::layout::LayoutView for VStackShowcase {
    fn size_that_fits(
        &self,
        _proposal: SizeProposal,
        _subviews: &[&dyn cvkg_core::layout::LayoutView],
        _cache: &mut cvkg_core::layout::LayoutCache,
    ) -> Size {
        Size {
            width: 400.0,
            height: 150.0,
        }
    }
    fn place_subviews(
        &self,
        _bounds: Rect,
        _subviews: &mut [&mut dyn cvkg_core::layout::LayoutView],
        _cache: &mut cvkg_core::layout::LayoutCache,
    ) {
    }
}

/// HStack showcase
#[derive(Clone)]
pub struct HStackShowcase;

impl View for HStackShowcase {
    type Body = cvkg_core::Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "HStackShowcase");
        let child_rect = Rect::new(0.0, 0.0, rect.width, rect.height);
        render_slot(
            renderer,
            child_rect,
            cvkg_components::HStack::new(24.0)
                .child(cvkg_components::Text::new("Left").font_size(32.0))
                .child(cvkg_components::Text::new("Middle").font_size(32.0))
                .child(cvkg_components::Text::new("Right").font_size(32.0)),
        );
        renderer.pop_vnode();
    }

    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, _proposal: SizeProposal) -> Size {
        Size {
            width: 400.0,
            height: 150.0,
        }
    }
}

impl cvkg_core::layout::LayoutView for HStackShowcase {
    fn size_that_fits(
        &self,
        _proposal: SizeProposal,
        _subviews: &[&dyn cvkg_core::layout::LayoutView],
        _cache: &mut cvkg_core::layout::LayoutCache,
    ) -> Size {
        Size {
            width: 400.0,
            height: 150.0,
        }
    }
    fn place_subviews(
        &self,
        _bounds: Rect,
        _subviews: &mut [&mut dyn cvkg_core::layout::LayoutView],
        _cache: &mut cvkg_core::layout::LayoutCache,
    ) {
    }
}

/// Grid showcase
#[derive(Clone)]
pub struct GridShowcase;

impl View for GridShowcase {
    type Body = cvkg_core::Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "GridShowcase");
        let child_rect = Rect::new(24.0, 24.0, 520.0, 260.0);
        render_slot(
            renderer,
            child_rect,
            cvkg_components::Grid::new(
                vec![
                    cvkg_components::GridTrack::Flex(1.0),
                    cvkg_components::GridTrack::Flex(1.0),
                ],
                vec![
                    cvkg_components::GridTrack::Fixed(96.0),
                    cvkg_components::GridTrack::Fixed(96.0),
                ],
            )
            .child(cvkg_components::Button::new("A", || {}))
            .child(cvkg_components::Button::new("B", || {}))
            .child(cvkg_components::Button::new("C", || {}))
            .child(cvkg_components::Button::new("D", || {})),
        );
        renderer.pop_vnode();
    }

    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, _proposal: SizeProposal) -> Size {
        Size {
            width: 400.0,
            height: 150.0,
        }
    }
}

impl cvkg_core::layout::LayoutView for GridShowcase {
    fn size_that_fits(
        &self,
        _proposal: SizeProposal,
        _subviews: &[&dyn cvkg_core::layout::LayoutView],
        _cache: &mut cvkg_core::layout::LayoutCache,
    ) -> Size {
        Size {
            width: 400.0,
            height: 150.0,
        }
    }
    fn place_subviews(
        &self,
        _bounds: Rect,
        _subviews: &mut [&mut dyn cvkg_core::layout::LayoutView],
        _cache: &mut cvkg_core::layout::LayoutCache,
    ) {
    }
}

/// Divider showcase
#[derive(Clone)]
pub struct DividerShowcase;

impl View for DividerShowcase {
    type Body = cvkg_core::Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "DividerShowcase");
        let child_rect = Rect::new(0.0, 0.0, rect.width, rect.height);
        render_slot(renderer, child_rect, cvkg_components::Divider::horizontal());
        renderer.pop_vnode();
    }

    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, _proposal: SizeProposal) -> Size {
        Size {
            width: 400.0,
            height: 150.0,
        }
    }
}

impl cvkg_core::layout::LayoutView for DividerShowcase {
    fn size_that_fits(
        &self,
        _proposal: SizeProposal,
        _subviews: &[&dyn cvkg_core::layout::LayoutView],
        _cache: &mut cvkg_core::layout::LayoutCache,
    ) -> Size {
        Size {
            width: 400.0,
            height: 150.0,
        }
    }
    fn place_subviews(
        &self,
        _bounds: Rect,
        _subviews: &mut [&mut dyn cvkg_core::layout::LayoutView],
        _cache: &mut cvkg_core::layout::LayoutCache,
    ) {
    }
}

/// Table showcase
#[derive(Clone)]
pub struct TableShowcase;

impl View for TableShowcase {
    type Body = cvkg_core::Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "TableShowcase");
        let child_rect = Rect::new(24.0, 24.0, 520.0, 260.0);
        render_slot(
            renderer,
            child_rect,
            cvkg_components::RunesTable::new(vec![
                "Alice".to_string(),
                "Bob".to_string(),
                "Carol".to_string(),
                "Dave".to_string(),
            ])
            .column("Name", 220.0, true, |name: &String| {
                cvkg_components::Text::new(name.clone())
            })
            .column("Length", 160.0, true, |name: &String| {
                cvkg_components::Text::new(format!("{} chars", name.len()))
            }),
        );
        renderer.pop_vnode();
    }

    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, _proposal: SizeProposal) -> Size {
        Size {
            width: 500.0,
            height: 300.0,
        }
    }
}

impl cvkg_core::layout::LayoutView for TableShowcase {
    fn size_that_fits(
        &self,
        _proposal: SizeProposal,
        _subviews: &[&dyn cvkg_core::layout::LayoutView],
        _cache: &mut cvkg_core::layout::LayoutCache,
    ) -> Size {
        Size {
            width: 500.0,
            height: 300.0,
        }
    }
    fn place_subviews(
        &self,
        _bounds: Rect,
        _subviews: &mut [&mut dyn cvkg_core::layout::LayoutView],
        _cache: &mut cvkg_core::layout::LayoutCache,
    ) {
    }
}

/// Badge showcase
#[derive(Clone)]
pub struct BadgeShowcase;

impl View for BadgeShowcase {
    type Body = cvkg_core::Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "BadgeShowcase");
        let child_rect = Rect::new(24.0, 24.0, 220.0, 32.0);
        render_slot(renderer, child_rect, cvkg_components::Badge::new("New"));
        renderer.pop_vnode();
    }

    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, _proposal: SizeProposal) -> Size {
        Size {
            width: 400.0,
            height: 150.0,
        }
    }
}

impl cvkg_core::layout::LayoutView for BadgeShowcase {
    fn size_that_fits(
        &self,
        _proposal: SizeProposal,
        _subviews: &[&dyn cvkg_core::layout::LayoutView],
        _cache: &mut cvkg_core::layout::LayoutCache,
    ) -> Size {
        Size {
            width: 400.0,
            height: 150.0,
        }
    }
    fn place_subviews(
        &self,
        _bounds: Rect,
        _subviews: &mut [&mut dyn cvkg_core::layout::LayoutView],
        _cache: &mut cvkg_core::layout::LayoutCache,
    ) {
    }
}

/// Avatar showcase
#[derive(Clone)]
pub struct AvatarShowcase;

impl View for AvatarShowcase {
    type Body = cvkg_core::Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "AvatarShowcase");
        let child_rect = Rect::new(24.0, 24.0, 64.0, 64.0);
        render_slot(renderer, child_rect, cvkg_components::Avatar::new("AL"));
        renderer.pop_vnode();
    }

    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, _proposal: SizeProposal) -> Size {
        Size {
            width: 400.0,
            height: 150.0,
        }
    }
}

impl cvkg_core::layout::LayoutView for AvatarShowcase {
    fn size_that_fits(
        &self,
        _proposal: SizeProposal,
        _subviews: &[&dyn cvkg_core::layout::LayoutView],
        _cache: &mut cvkg_core::layout::LayoutCache,
    ) -> Size {
        Size {
            width: 400.0,
            height: 150.0,
        }
    }
    fn place_subviews(
        &self,
        _bounds: Rect,
        _subviews: &mut [&mut dyn cvkg_core::layout::LayoutView],
        _cache: &mut cvkg_core::layout::LayoutCache,
    ) {
    }
}

/// Progress showcase
#[derive(Clone)]
pub struct ProgressShowcase;

impl View for ProgressShowcase {
    type Body = cvkg_core::Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "ProgressShowcase");
        let child_rect = Rect::new(24.0, 40.0, 360.0, 16.0);
        render_slot(renderer, child_rect, cvkg_components::Progress::new(0.65));
        renderer.pop_vnode();
    }

    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, _proposal: SizeProposal) -> Size {
        Size {
            width: 400.0,
            height: 150.0,
        }
    }
}

impl cvkg_core::layout::LayoutView for ProgressShowcase {
    fn size_that_fits(
        &self,
        _proposal: SizeProposal,
        _subviews: &[&dyn cvkg_core::layout::LayoutView],
        _cache: &mut cvkg_core::layout::LayoutCache,
    ) -> Size {
        Size {
            width: 400.0,
            height: 150.0,
        }
    }
    fn place_subviews(
        &self,
        _bounds: Rect,
        _subviews: &mut [&mut dyn cvkg_core::layout::LayoutView],
        _cache: &mut cvkg_core::layout::LayoutCache,
    ) {
    }
}

/// Toast showcase
#[derive(Clone)]
pub struct ToastShowcase;

impl View for ToastShowcase {
    type Body = cvkg_core::Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "ToastShowcase");
        let child_rect = Rect::new(24.0, 24.0, 360.0, 90.0);
        let mut manager = cvkg_components::ToastManager::new();
        manager.info("Saved", "Your changes were saved");
        render_slot(renderer, child_rect, manager);
        renderer.pop_vnode();
    }

    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, _proposal: SizeProposal) -> Size {
        Size {
            width: 400.0,
            height: 150.0,
        }
    }
}

impl cvkg_core::layout::LayoutView for ToastShowcase {
    fn size_that_fits(
        &self,
        _proposal: SizeProposal,
        _subviews: &[&dyn cvkg_core::layout::LayoutView],
        _cache: &mut cvkg_core::layout::LayoutCache,
    ) -> Size {
        Size {
            width: 400.0,
            height: 150.0,
        }
    }
    fn place_subviews(
        &self,
        _bounds: Rect,
        _subviews: &mut [&mut dyn cvkg_core::layout::LayoutView],
        _cache: &mut cvkg_core::layout::LayoutCache,
    ) {
    }
}

/// Alert showcase
#[derive(Clone)]
pub struct AlertShowcase;

impl View for AlertShowcase {
    type Body = cvkg_core::Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "AlertShowcase");
        let child_rect = Rect::new(24.0, 24.0, 420.0, 80.0);
        render_slot(
            renderer,
            child_rect,
            cvkg_components::Alert::new("Heads up", "Something needs attention")
                .kind(cvkg_components::AlertKind::Warning),
        );
        renderer.pop_vnode();
    }

    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, _proposal: SizeProposal) -> Size {
        Size {
            width: 400.0,
            height: 150.0,
        }
    }
}

impl cvkg_core::layout::LayoutView for AlertShowcase {
    fn size_that_fits(
        &self,
        _proposal: SizeProposal,
        _subviews: &[&dyn cvkg_core::layout::LayoutView],
        _cache: &mut cvkg_core::layout::LayoutCache,
    ) -> Size {
        Size {
            width: 400.0,
            height: 150.0,
        }
    }
    fn place_subviews(
        &self,
        _bounds: Rect,
        _subviews: &mut [&mut dyn cvkg_core::layout::LayoutView],
        _cache: &mut cvkg_core::layout::LayoutCache,
    ) {
    }
}

/// Skeleton showcase
#[derive(Clone)]
pub struct SkeletonShowcase;

impl View for SkeletonShowcase {
    type Body = cvkg_core::Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "SkeletonShowcase");
        let child_rect = Rect::new(24.0, 24.0, 360.0, 60.0);
        render_slot(renderer, child_rect, cvkg_components::DraumaSkeleton::new());
        renderer.pop_vnode();
    }

    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, _proposal: SizeProposal) -> Size {
        Size {
            width: 400.0,
            height: 150.0,
        }
    }
}

impl cvkg_core::layout::LayoutView for SkeletonShowcase {
    fn size_that_fits(
        &self,
        _proposal: SizeProposal,
        _subviews: &[&dyn cvkg_core::layout::LayoutView],
        _cache: &mut cvkg_core::layout::LayoutCache,
    ) -> Size {
        Size {
            width: 400.0,
            height: 150.0,
        }
    }
    fn place_subviews(
        &self,
        _bounds: Rect,
        _subviews: &mut [&mut dyn cvkg_core::layout::LayoutView],
        _cache: &mut cvkg_core::layout::LayoutCache,
    ) {
    }
}

/// Tabs showcase
#[derive(Clone)]
pub struct TabsShowcase;

impl View for TabsShowcase {
    type Body = cvkg_core::Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "TabsShowcase");
        let child_rect = Rect::new(24.0, 24.0, 480.0, 200.0);
        render_slot(
            renderer,
            child_rect,
            cvkg_components::Tabs::new(
                vec!["Overview".to_string(), "Details".to_string()],
                0,
                |_| {},
            ),
        );
        renderer.pop_vnode();
    }

    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, _proposal: SizeProposal) -> Size {
        Size {
            width: 400.0,
            height: 200.0,
        }
    }
}

impl cvkg_core::layout::LayoutView for TabsShowcase {
    fn size_that_fits(
        &self,
        _proposal: SizeProposal,
        _subviews: &[&dyn cvkg_core::layout::LayoutView],
        _cache: &mut cvkg_core::layout::LayoutCache,
    ) -> Size {
        Size {
            width: 400.0,
            height: 200.0,
        }
    }
    fn place_subviews(
        &self,
        _bounds: Rect,
        _subviews: &mut [&mut dyn cvkg_core::layout::LayoutView],
        _cache: &mut cvkg_core::layout::LayoutCache,
    ) {
    }
}

/// Breadcrumb showcase
#[derive(Clone)]
pub struct BreadcrumbShowcase;

impl View for BreadcrumbShowcase {
    type Body = cvkg_core::Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "BreadcrumbShowcase");
        let child_rect = Rect::new(24.0, 24.0, 480.0, 40.0);
        render_slot(
            renderer,
            child_rect,
            cvkg_components::Breadcrumb::new(vec![
                cvkg_components::BreadcrumbItem::new("Home"),
                cvkg_components::BreadcrumbItem::new("Gallery"),
            ]),
        );
        renderer.pop_vnode();
    }

    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, _proposal: SizeProposal) -> Size {
        Size {
            width: 400.0,
            height: 150.0,
        }
    }
}

impl cvkg_core::layout::LayoutView for BreadcrumbShowcase {
    fn size_that_fits(
        &self,
        _proposal: SizeProposal,
        _subviews: &[&dyn cvkg_core::layout::LayoutView],
        _cache: &mut cvkg_core::layout::LayoutCache,
    ) -> Size {
        Size {
            width: 400.0,
            height: 150.0,
        }
    }
    fn place_subviews(
        &self,
        _bounds: Rect,
        _subviews: &mut [&mut dyn cvkg_core::layout::LayoutView],
        _cache: &mut cvkg_core::layout::LayoutCache,
    ) {
    }
}

/// Pagination showcase
#[derive(Clone)]
pub struct PaginationShowcase;

impl View for PaginationShowcase {
    type Body = cvkg_core::Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "PaginationShowcase");
        let child_rect = Rect::new(24.0, 24.0, 320.0, 48.0);
        render_slot(
            renderer,
            child_rect,
            cvkg_components::Pagination::new(5, |_| {}),
        );
        renderer.pop_vnode();
    }

    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, _proposal: SizeProposal) -> Size {
        Size {
            width: 400.0,
            height: 150.0,
        }
    }
}

impl cvkg_core::layout::LayoutView for PaginationShowcase {
    fn size_that_fits(
        &self,
        _proposal: SizeProposal,
        _subviews: &[&dyn cvkg_core::layout::LayoutView],
        _cache: &mut cvkg_core::layout::LayoutCache,
    ) -> Size {
        Size {
            width: 400.0,
            height: 150.0,
        }
    }
    fn place_subviews(
        &self,
        _bounds: Rect,
        _subviews: &mut [&mut dyn cvkg_core::layout::LayoutView],
        _cache: &mut cvkg_core::layout::LayoutCache,
    ) {
    }
}

/// ColorPicker showcase
#[derive(Clone)]
pub struct ColorPickerShowcase;

impl View for ColorPickerShowcase {
    type Body = cvkg_core::Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "ColorPickerShowcase");
        let child_rect = Rect::new(24.0, 24.0, 360.0, 220.0);
        render_slot(
            renderer,
            child_rect,
            cvkg_components::ColorPicker::new([0.2, 0.4, 0.8, 1.0]),
        );
        renderer.pop_vnode();
    }

    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, _proposal: SizeProposal) -> Size {
        Size {
            width: 400.0,
            height: 300.0,
        }
    }
}

impl cvkg_core::layout::LayoutView for ColorPickerShowcase {
    fn size_that_fits(
        &self,
        _proposal: SizeProposal,
        _subviews: &[&dyn cvkg_core::layout::LayoutView],
        _cache: &mut cvkg_core::layout::LayoutCache,
    ) -> Size {
        Size {
            width: 400.0,
            height: 300.0,
        }
    }
    fn place_subviews(
        &self,
        _bounds: Rect,
        _subviews: &mut [&mut dyn cvkg_core::layout::LayoutView],
        _cache: &mut cvkg_core::layout::LayoutCache,
    ) {
    }
}

/// CommandPalette showcase
#[derive(Clone)]
pub struct CommandPaletteShowcase;

impl View for CommandPaletteShowcase {
    type Body = cvkg_core::Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "CommandPaletteShowcase");
        let child_rect = Rect::new(0.0, 0.0, rect.width, rect.height);
        render_slot(
            renderer,
            child_rect,
            cvkg_components::CommandPalette::new().search("").open(),
        );
        renderer.pop_vnode();
    }

    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, _proposal: SizeProposal) -> Size {
        Size {
            width: 500.0,
            height: 300.0,
        }
    }
}

impl cvkg_core::layout::LayoutView for CommandPaletteShowcase {
    fn size_that_fits(
        &self,
        _proposal: SizeProposal,
        _subviews: &[&dyn cvkg_core::layout::LayoutView],
        _cache: &mut cvkg_core::layout::LayoutCache,
    ) -> Size {
        Size {
            width: 500.0,
            height: 300.0,
        }
    }
    fn place_subviews(
        &self,
        _bounds: Rect,
        _subviews: &mut [&mut dyn cvkg_core::layout::LayoutView],
        _cache: &mut cvkg_core::layout::LayoutCache,
    ) {
    }
}

/// Sidebar showcase
#[derive(Clone)]
pub struct SidebarShowcase;

impl View for SidebarShowcase {
    type Body = cvkg_core::Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "SidebarShowcase");
        let child_rect = Rect::new(0.0, 0.0, rect.width, rect.height);
        render_slot(
            renderer,
            child_rect,
            cvkg_components::chrome::NiflheimSidebar::new(vec![
                cvkg_components::chrome::SidebarItem::new("home", "Home"),
                cvkg_components::chrome::SidebarItem::new("gallery", "Gallery"),
            ]),
        );
        renderer.pop_vnode();
    }

    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, _proposal: SizeProposal) -> Size {
        Size {
            width: 240.0,
            height: 500.0,
        }
    }
}

impl cvkg_core::layout::LayoutView for SidebarShowcase {
    fn size_that_fits(
        &self,
        _proposal: SizeProposal,
        _subviews: &[&dyn cvkg_core::layout::LayoutView],
        _cache: &mut cvkg_core::layout::LayoutCache,
    ) -> Size {
        Size {
            width: 240.0,
            height: 500.0,
        }
    }
    fn place_subviews(
        &self,
        _bounds: Rect,
        _subviews: &mut [&mut dyn cvkg_core::layout::LayoutView],
        _cache: &mut cvkg_core::layout::LayoutCache,
    ) {
    }
}

/// Docking workspace showcase
#[derive(Clone)]
pub struct DockingWorkspaceShowcase;

impl View for DockingWorkspaceShowcase {
    type Body = cvkg_core::Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "DockingWorkspaceShowcase");
        let child_rect = Rect::new(0.0, 0.0, rect.width, rect.height);
        render_slot(
            renderer,
            child_rect,
            cvkg_components::prelude::DockingWorkspace::new()
                .panel(
                    "main",
                    "Main",
                    cvkg_components::Text::new("Dock content"),
                    cvkg_components::PanelPosition::Center,
                )
                .active("main"),
        );
        renderer.pop_vnode();
    }

    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, _proposal: SizeProposal) -> Size {
        Size {
            width: 600.0,
            height: 400.0,
        }
    }
}

impl cvkg_core::layout::LayoutView for DockingWorkspaceShowcase {
    fn size_that_fits(
        &self,
        _proposal: SizeProposal,
        _subviews: &[&dyn cvkg_core::layout::LayoutView],
        _cache: &mut cvkg_core::layout::LayoutCache,
    ) -> Size {
        Size {
            width: 600.0,
            height: 400.0,
        }
    }
    fn place_subviews(
        &self,
        _bounds: Rect,
        _subviews: &mut [&mut dyn cvkg_core::layout::LayoutView],
        _cache: &mut cvkg_core::layout::LayoutCache,
    ) {
    }
}

/// Virtual list showcase
#[derive(Clone)]
pub struct VirtualListShowcase;

impl View for VirtualListShowcase {
    type Body = cvkg_core::Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "VirtualListShowcase");
        let child_rect = Rect::new(0.0, 0.0, rect.width, rect.height);
        render_slot(
            renderer,
            child_rect,
            cvkg_components::VirtualList::new(
                (0..1000).collect::<Vec<i32>>(),
                24.0,
                |item: &i32, _| cvkg_components::Text::new(format!("Item {item}")),
            ),
        );
        renderer.pop_vnode();
    }

    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, _proposal: SizeProposal) -> Size {
        Size {
            width: 400.0,
            height: 300.0,
        }
    }
}

impl cvkg_core::layout::LayoutView for VirtualListShowcase {
    fn size_that_fits(
        &self,
        _proposal: SizeProposal,
        _subviews: &[&dyn cvkg_core::layout::LayoutView],
        _cache: &mut cvkg_core::layout::LayoutCache,
    ) -> Size {
        Size {
            width: 400.0,
            height: 300.0,
        }
    }
    fn place_subviews(
        &self,
        _bounds: Rect,
        _subviews: &mut [&mut dyn cvkg_core::layout::LayoutView],
        _cache: &mut cvkg_core::layout::LayoutCache,
    ) {
    }
}
