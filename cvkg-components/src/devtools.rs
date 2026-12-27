use crate::theme;
use cvkg_core::{Never, Rect, Renderer, View};
use cvkg_vdom::VDom;
// No imports needed from crate for now

/// Display-only [`View`] with no event handlers; state is driven by its constructor or fields.
/// A HUD-style inspector for the Virtual DOM.
pub struct VdomInspector {
    vdom: std::sync::Arc<VDom>,
}

impl VdomInspector {
    /// Create a new VdomInspector.
    pub fn new(vdom: std::sync::Arc<VDom>) -> Self {
        Self { vdom }
    }
}

impl View for VdomInspector {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        // Render a semi-transparent panel on the right
        let panel_width = 300.0;
        let panel_rect = Rect {
            x: rect.x + rect.width - panel_width,
            y: rect.y,
            width: panel_width,
            height: rect.height,
        };

        // Bifrost background
        if crate::theme::glassmorphism_enabled() {
            renderer.bifrost(panel_rect, 20.0, 0.5, 0.8);
        }
        renderer.fill_rect(
            panel_rect,
            theme::with_alpha(theme::surface_elevated(), 0.8),
        );
        renderer.stroke_rect(panel_rect, theme::accent(), 1.0);

        // Title
        let title_rect = Rect {
            x: panel_rect.x + 10.0,
            y: panel_rect.y + 10.0,
            width: panel_width - 20.0,
            height: 30.0,
        };
        renderer.draw_text_raw(
            "VDOM INSPECTOR",
            title_rect.x,
            title_rect.y,
            16.0,
            theme::accent(),
        );

        // Hierarchy
        if let Some(root_id) = self.vdom.root {
            self.render_node(
                renderer,
                root_id,
                panel_rect.x + 10.0,
                panel_rect.y + 50.0,
                0,
            );
        }
    }
}

impl VdomInspector {
    fn render_node(
        &self,
        renderer: &mut dyn Renderer,
        id: cvkg_vdom::NodeId,
        x: f32,
        y: f32,
        depth: usize,
    ) -> f32 {
        let mut current_y = y;
        if let Some(node) = self.vdom.nodes.get(&id) {
            let indent = depth as f32 * 15.0;
            let node_label = format!("{} (ID: {})", node.component_type, id.0);

            renderer.draw_text_raw(&node_label, x + indent, current_y, 12.0, theme::text());
            current_y += 20.0;

            for child_id in &node.children {
                current_y = self.render_node(renderer, *child_id, x, current_y, depth + 1);
            }
        }
        current_y
    }
}

/// Display-only [`View`] with no event handlers; state is driven by its constructor or fields.
/// A HUD-style overlay for performance telemetry.
pub struct TelemetryOverlay;

impl View for TelemetryOverlay {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        let telemetry = renderer.get_telemetry();

        let panel_width = 240.0;
        let panel_height = 280.0;
        let panel_rect = Rect {
            x: rect.x + 10.0,
            y: rect.y + 10.0,
            width: panel_width,
            height: panel_height,
        };

        // Bifrost background (frosted glass)
        if crate::theme::glassmorphism_enabled() {
            renderer.bifrost(panel_rect, 15.0, 0.3, 0.7);
        }
        renderer.fill_rect(
            panel_rect,
            theme::with_alpha(theme::surface_elevated(), 0.8),
        );
        renderer.stroke_rect(panel_rect, theme::with_alpha(theme::accent(), 0.5), 1.0);

        let mut y = panel_rect.y + 20.0;
        let x = panel_rect.x + 15.0;
        let line_h = 18.0;

        // Title
        renderer.draw_text_raw("SYSTEM_TELEMETRY", x, y, 14.0, theme::accent());
        y += 25.0;

        // Frame timing
        renderer.draw_text_raw(
            &format!("FRAME: {:.2} ms", telemetry.frame_time_ms),
            x,
            y,
            12.0,
            theme::text(),
        );
        y += line_h;

        // Pass timing breakdown
        renderer.draw_text_raw(
            &format!("  INPUT:  {:.2} ms", telemetry.input_time_ms),
            x,
            y,
            10.0,
            theme::text_muted(),
        );
        y += line_h;
        renderer.draw_text_raw(
            &format!("  LAYOUT: {:.2} ms", telemetry.layout_time_ms),
            x,
            y,
            10.0,
            theme::text_muted(),
        );
        y += line_h;
        renderer.draw_text_raw(
            &format!("  STATE:  {:.2} ms", telemetry.state_flush_time_ms),
            x,
            y,
            10.0,
            theme::text_muted(),
        );
        y += line_h;
        renderer.draw_text_raw(
            &format!("  DRAW:   {:.2} ms", telemetry.draw_time_ms),
            x,
            y,
            10.0,
            theme::text_muted(),
        );
        y += line_h;
        renderer.draw_text_raw(
            &format!("  SUBMIT: {:.2} ms", telemetry.gpu_submit_time_ms),
            x,
            y,
            10.0,
            theme::text_muted(),
        );
        y += 25.0;

        // GPU Stats
        renderer.draw_text_raw("GPU_RESOURCES", x, y, 12.0, theme::warning());
        y += 20.0;
        renderer.draw_text_raw(
            &format!("VRAM_TOTAL: {:.2} MB", telemetry.vram_usage_mb),
            x,
            y,
            11.0,
            theme::text(),
        );
        y += line_h;
        renderer.draw_text_raw(
            &format!("  TEX: {:.2} MB", telemetry.vram_textures_mb),
            x,
            y,
            10.0,
            theme::text_muted(),
        );
        y += line_h;
        renderer.draw_text_raw(
            &format!("  BUF: {:.2} MB", telemetry.vram_buffers_mb),
            x,
            y,
            10.0,
            theme::text_muted(),
        );
        y += 25.0;

        // Draw calls & Vertices
        renderer.draw_text_raw(
            &format!("DRAW_CALLS: {}", telemetry.draw_calls),
            x,
            y,
            11.0,
            theme::text(),
        );
        y += line_h;
        renderer.draw_text_raw(
            &format!("VERTICES:   {}", telemetry.vertices),
            x,
            y,
            11.0,
            theme::text(),
        );
    }
}

/// Display-only [`View`] with no event handlers; state is driven by its constructor or fields.
/// A visual overlay showing layout constraints and boundaries.
pub struct ConstraintOverlay {
    /// Whether to show the overlay
    pub enabled: bool,
    /// Color for constraint lines (RGBA)
    pub constraint_color: [f32; 4],
    /// Color for padding areas (RGBA)
    pub padding_color: [f32; 4],
    /// Color for margin bands (RGBA)
    pub margin_color: [f32; 4],
    /// Width of the outer margin band in pixels.
    pub margin: f32,
    /// Width of the inner padding band in pixels.
    pub padding: f32,
    /// Show margin visualization
    pub show_margins: bool,
    /// Show padding visualization
    pub show_padding: bool,
}

impl Default for ConstraintOverlay {
    fn default() -> Self {
        Self {
            enabled: true,
            constraint_color: theme::accent(),
            padding_color: theme::with_alpha(theme::warning(), 0.30),
            margin_color: theme::with_alpha(theme::info(), 0.25),
            margin: 16.0,
            padding: 12.0,
            show_margins: true,
            show_padding: true,
        }
    }
}

impl View for ConstraintOverlay {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        if !self.enabled {
            return;
        }

        // Margin band: outer ring between `rect` and the inset content box.
        if self.show_margins && self.margin > 0.0 {
            let m = self.margin.min(rect.width * 0.45).min(rect.height * 0.45);
            let inner = Rect::new(
                rect.x + m,
                rect.y + m,
                rect.width - 2.0 * m,
                rect.height - 2.0 * m,
            );
            renderer.fill_rect(Rect::new(rect.x, rect.y, rect.width, m), self.margin_color);
            renderer.fill_rect(
                Rect::new(rect.x, inner.y + inner.height, rect.width, m),
                self.margin_color,
            );
            renderer.fill_rect(
                Rect::new(rect.x, inner.y, m, inner.height),
                self.margin_color,
            );
            renderer.fill_rect(
                Rect::new(inner.x + inner.width, inner.y, m, inner.height),
                self.margin_color,
            );
            renderer.stroke_rect(inner, self.margin_color, 1.0);
        }

        // Padding band: inner ring between the inset content box and the inner content.
        if self.show_padding && self.padding > 0.0 {
            let m = self.margin.min(rect.width * 0.45).min(rect.height * 0.45);
            let middle = Rect::new(
                rect.x + m,
                rect.y + m,
                rect.width - 2.0 * m,
                rect.height - 2.0 * m,
            );
            let p = self
                .padding
                .min(middle.width * 0.45)
                .min(middle.height * 0.45);
            let content = Rect::new(
                middle.x + p,
                middle.y + p,
                middle.width - 2.0 * p,
                middle.height - 2.0 * p,
            );
            renderer.fill_rect(
                Rect::new(middle.x, middle.y, middle.width, p),
                self.padding_color,
            );
            renderer.fill_rect(
                Rect::new(middle.x, content.y + content.height, middle.width, p),
                self.padding_color,
            );
            renderer.fill_rect(
                Rect::new(middle.x, content.y, p, content.height),
                self.padding_color,
            );
            renderer.fill_rect(
                Rect::new(content.x + content.width, content.y, p, content.height),
                self.padding_color,
            );
            renderer.stroke_rect(content, self.padding_color, 1.0);
        }

        // Draw main constraint boundary
        renderer.stroke_rect(rect, self.constraint_color, 1.0);
        renderer.draw_text_raw(
            &format!("M {:.0} / P {:.0}", self.margin, self.padding),
            rect.x + 12.0,
            rect.y + 12.0,
            12.0,
            theme::text(),
        );

        // Draw corner markers for precise alignment
        let marker_size = 8.0;

        // Top-left
        renderer.fill_rect(
            Rect {
                x: rect.x - marker_size / 2.0,
                y: rect.y - marker_size / 2.0,
                width: marker_size,
                height: marker_size,
            },
            self.constraint_color,
        );

        // Top-right
        renderer.fill_rect(
            Rect {
                x: rect.x + rect.width - marker_size / 2.0,
                y: rect.y - marker_size / 2.0,
                width: marker_size,
                height: marker_size,
            },
            self.constraint_color,
        );

        // Bottom-left
        renderer.fill_rect(
            Rect {
                x: rect.x - marker_size / 2.0,
                y: rect.y + rect.height - marker_size / 2.0,
                width: marker_size,
                height: marker_size,
            },
            self.constraint_color,
        );

        // Bottom-right
        renderer.fill_rect(
            Rect {
                x: rect.x + rect.width - marker_size / 2.0,
                y: rect.y + rect.height - marker_size / 2.0,
                width: marker_size,
                height: marker_size,
            },
            self.constraint_color,
        );

        // Center crosshairs
        renderer.fill_rect(
            Rect {
                x: rect.x + rect.width / 2.0 - 0.5,
                y: rect.y,
                width: 1.0,
                height: rect.height,
            },
            [
                self.constraint_color[0],
                self.constraint_color[1],
                self.constraint_color[2],
                0.4,
            ],
        );
        renderer.fill_rect(
            Rect {
                x: rect.x,
                y: rect.y + rect.height / 2.0 - 0.5,
                width: rect.width,
                height: 1.0,
            },
            [
                self.constraint_color[0],
                self.constraint_color[1],
                self.constraint_color[2],
                0.4,
            ],
        );
    }
}

impl ConstraintOverlay {
    /// Create a new constraint overlay with default settings.
    pub fn new() -> Self {
        Self::default()
    }

    /// Enable or disable the overlay.
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Set the constraint color.
    pub fn constraint_color(mut self, color: [f32; 4]) -> Self {
        self.constraint_color = color;
        self
    }

    /// Set the padding visualization color.
    pub fn padding_color(mut self, color: [f32; 4]) -> Self {
        self.padding_color = color;
        self
    }

    /// Set the margin band color.
    pub fn margin_color(mut self, color: [f32; 4]) -> Self {
        self.margin_color = color;
        self
    }

    /// Set the margin band width in pixels.
    pub fn margins(mut self, margin: f32) -> Self {
        self.margin = margin.max(0.0);
        self
    }

    /// Set the padding band width in pixels.
    pub fn padding(mut self, padding: f32) -> Self {
        self.padding = padding.max(0.0);
        self
    }

    /// Toggle margin band visualization.
    pub fn show_margins(mut self, show: bool) -> Self {
        self.show_margins = show;
        self
    }

    /// Toggle padding band visualization.
    pub fn show_padding(mut self, show: bool) -> Self {
        self.show_padding = show;
        self
    }
}
