//! Proof composites built solely from utility atoms, semantic tokens, and `Surface`.
//!
//! Demonstrates the utility-first / atomic / native-foundation stack:
//! `Utility` declarations -> `AtomRegistry` (dedupe) -> `ResolvedStyle` ->
//! native Taffy constraints + renderer draw primitives.

use crate::primitive::Text;
use crate::surface::{Surface, SurfaceStyle};
use crate::HStack;
use cvkg_core::{AnyView, Never, Rect, Renderer, Size, View};
use cvkg_core::layout::SizeProposal;
use cvkg_layout::{AtomRegistry, CompiledStyle, TokenPalette, Utility};

/// Default semantic token palette (matches `cvkg-genui::SemanticTokens::ruck_defaults`).
pub fn ruck_palette() -> TokenPalette {
    let mut p = TokenPalette::new();
    let hex = |s: &str| -> [f32; 4] {
        let v = u32::from_str_radix(s.trim_start_matches('#'), 16).unwrap_or(0);
        [
            ((v >> 16) & 0xFF) as f32 / 255.0,
            ((v >> 8) & 0xFF) as f32 / 255.0,
            (v & 0xFF) as f32 / 255.0,
            1.0,
        ]
    };
    p.insert("gold", hex("#c9a24d"));
    p.insert("gold-2", hex("#e2c36f"));
    p.insert("on-gold", hex("#1a1408"));
    p.insert("bg", hex("#0e0f12"));
    p.insert("surface", hex("#17191d"));
    p.insert("line", hex("#2a2d33"));
    p.insert("line-strong", hex("#4a4f59"));
    p.insert("text", hex("#f3f1ea"));
    p.insert("text-muted", hex("#a7a39a"));
    p.insert("green-bg", hex("#132418"));
    p.insert("green-line", hex("#2f7a4a"));
    p.insert("green", hex("#7bd39a"));
    p.insert("red-bg", hex("#2a1414"));
    p.insert("red-line", hex("#8a3a3a"));
    p.insert("red", hex("#f08a8a"));
    p.insert("blue-bg", hex("#132033"));
    p.insert("blue-line", hex("#3d6ea8"));
    p.insert("blue", hex("#8cb8ff"));
    p
}

fn status_tokens(v: StatusVariant) -> (&'static str, &'static str, &'static str) {
    match v {
        StatusVariant::Success => ("green-bg", "green-line", "green"),
        StatusVariant::Danger => ("red-bg", "red-line", "red"),
        StatusVariant::Info => ("blue-bg", "blue-line", "blue"),
        StatusVariant::Warning => ("gold-2", "gold", "on-gold"),
        StatusVariant::Neutral => ("surface", "line", "text"),
    }
}

/// Semantic status variant (paired bg / line / fg tokens).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StatusVariant {
    Success,
    Danger,
    Info,
    Warning,
    Neutral,
}

/// Compact status label with paired semantic tokens; styled entirely via atoms.
#[derive(Clone)]
pub struct StatusChip {
    label: String,
    variant: StatusVariant,
    compiled: CompiledStyle,
    palette: TokenPalette,
}

impl StatusChip {
    /// Create a chip with the given label and status variant.
    pub fn new(registry: &mut AtomRegistry, label: impl Into<String>, variant: StatusVariant) -> Self {
        let (bg, line, _) = status_tokens(variant);
        let utility = Utility::new()
            .padding_x(8.0)
            .padding_y(4.0)
            .radius(6.0)
            .fill_token(bg)
            .border_token(line, 1.0)
            .line_clamp(1);
        Self {
            label: label.into(),
            variant,
            compiled: registry.compile(&utility),
            palette: ruck_palette(),
        }
    }

    /// Status variant.
    pub fn variant(&self) -> StatusVariant {
        self.variant
    }

    /// Compiled atomic style (for inspection / dedupe checks).
    pub fn compiled(&self) -> &CompiledStyle {
        &self.compiled
    }
}

impl View for StatusChip {
    type Body = Never;

    fn body(self) -> Self::Body {
        unreachable!("StatusChip is a primitive composite")
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        let r = &self.compiled.resolved;
        renderer.push_vnode(rect, "StatusChip");
        renderer.register_a11y("status", &self.label);

        let surface = Surface::new(SurfaceStyle::from_resolved(r, &self.palette));
        surface.render(renderer, Rect::new(0.0, 0.0, rect.width, rect.height));

        let (_, _, fg_token) = status_tokens(self.variant);
        let fg = self
            .palette
            .get(fg_token)
            .unwrap_or([1.0, 1.0, 1.0, 1.0]);
        let p = r.padding;
        let inner = Rect::new(
            p.leading,
            p.top,
            (rect.width - p.leading - p.trailing).max(0.0),
            (rect.height - p.top - p.bottom).max(0.0),
        );
        Text::new(self.label.clone())
            .font_size(12.0)
            .color(fg)
            .truncate(true)
            .render(renderer, inner);
        renderer.pop_vnode();
    }
}

/// Application top bar: configurable height (default 56px), crumb + title +
/// trailing actions, styled with utility atoms and a bottom hairline.
#[derive(Clone)]
pub struct AppTopbar {
    crumb: String,
    title: String,
    height: f32,
    actions: Vec<AnyView>,
    compiled: CompiledStyle,
    palette: TokenPalette,
}

impl AppTopbar {
    /// Standard topbar height.
    pub const HEIGHT: f32 = 56.0;

    /// Create a topbar with breadcrumb, title, and no actions.
    pub fn new(registry: &mut AtomRegistry, crumb: impl Into<String>, title: impl Into<String>) -> Self {
        let utility = Utility::new().fill_token("bg");
        Self {
            crumb: crumb.into(),
            title: title.into(),
            height: Self::HEIGHT,
            actions: Vec::new(),
            compiled: registry.compile(&utility),
            palette: ruck_palette(),
        }
    }

    /// Configure the bar height (used by `intrinsic_size` and vertical layout).
    pub fn height(mut self, height: f32) -> Self {
        self.height = height.max(0.0);
        self
    }

    /// Configured bar height.
    pub fn bar_height(&self) -> f32 {
        self.height
    }

    /// Add a trailing action view (e.g. a button).
    pub fn action<V: View + Clone + 'static>(mut self, view: V) -> Self {
        self.actions.push(view.erase());
        self
    }

    /// Compiled atomic style.
    pub fn compiled(&self) -> &CompiledStyle {
        &self.compiled
    }
}

impl View for AppTopbar {
    type Body = Never;

    fn body(self) -> Self::Body {
        unreachable!("AppTopbar is a composite view")
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        let r = &self.compiled.resolved;
        renderer.push_vnode(rect, "AppTopbar");

        let surface = Surface::new(SurfaceStyle::from_resolved(r, &self.palette));
        surface.render(renderer, Rect::new(0.0, 0.0, rect.width, rect.height));

        // Bottom hairline (inset 0.5px to sit on the pixel grid).
        let line = self
            .palette
            .get("line")
            .unwrap_or([0.2, 0.2, 0.2, 1.0]);
        renderer.fill_rect(Rect::new(0.0, (rect.height - 1.0).max(0.0), rect.width, 1.0), line);

        let muted = self
            .palette
            .get("text-muted")
            .unwrap_or([0.7, 0.7, 0.7, 1.0]);
        let fg = self.palette.get("text").unwrap_or([1.0, 1.0, 1.0, 1.0]);

        let h = self.height.min(rect.height);
        let text_w = (rect.width - 32.0).max(0.0);
        if h >= 48.0 {
            Text::new(self.crumb.clone())
                .font_size(12.0)
                .color(muted)
                .truncate(true)
                .render(renderer, Rect::new(16.0, 8.0, text_w, 16.0));
            Text::new(self.title.clone())
                .font_size(18.0)
                .color(fg)
                .truncate(true)
                .render(renderer, Rect::new(16.0, ((h - 24.0) / 2.0 + 6.0).min(h - 24.0), text_w, 24.0));
        } else {
            // Compact mode: title only, vertically centered.
            Text::new(self.title.clone())
                .font_size(18.0)
                .color(fg)
                .truncate(true)
                .render(renderer, Rect::new(16.0, ((h - 24.0) / 2.0).max(0.0), text_w, 24.0));
        }

        if !self.actions.is_empty() {
            let mut stack = HStack::new(8.0);
            for action in &self.actions {
                stack = stack.child(action.clone());
            }
            let proposal = SizeProposal::new(None, Some(rect.height));
            let sz = stack.intrinsic_size(renderer, proposal);
            let w = sz.width.min((rect.width - 32.0).max(0.0));
            stack.render(
                renderer,
                Rect::new(rect.width - 16.0 - w, (rect.height - sz.height).max(0.0) / 2.0, w, sz.height),
            );
        }

        renderer.pop_vnode();
    }

    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, proposal: SizeProposal) -> Size {
        Size {
            width: proposal.width.unwrap_or(0.0),
            height: self.height,
        }
    }
}

/// Compact metric tile with label, value, and optional semantic accent token.
#[derive(Clone)]
pub struct MetricTile {
    label: String,
    value: String,
    accent_token: String,
    compiled: CompiledStyle,
    palette: TokenPalette,
}

impl MetricTile {
    /// Create a metric tile with label, value, and an accent token (e.g. `gold-2`).
    pub fn new(
        registry: &mut AtomRegistry,
        label: impl Into<String>,
        value: impl Into<String>,
        accent_token: impl Into<String>,
    ) -> Self {
        let utility = Utility::new()
            .padding(16.0)
            .radius(8.0)
            .fill_token("surface")
            .border_token("line", 1.0);
        Self {
            label: label.into(),
            value: value.into(),
            accent_token: accent_token.into(),
            compiled: registry.compile(&utility),
            palette: ruck_palette(),
        }
    }
}

impl View for MetricTile {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!("MetricTile is a primitive composite")
    }
    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "MetricTile");
        Surface::new(SurfaceStyle::from_resolved(&self.compiled.resolved, &self.palette))
            .render(renderer, Rect::new(0.0, 0.0, rect.width, rect.height));
        let muted = self.palette.get("text-muted").unwrap_or([0.7, 0.7, 0.7, 1.0]);
        let accent = self
            .palette
            .get(&self.accent_token)
            .unwrap_or([1.0, 1.0, 1.0, 1.0]);
        let w = (rect.width - 32.0).max(0.0);
        Text::new(self.label.clone())
            .font_size(12.0)
            .color(muted)
            .line_clamp(1)
            .render(renderer, Rect::new(16.0, 12.0, w, 16.0));
        Text::new(self.value.clone())
            .font_size(24.0)
            .color(accent)
            .line_clamp(1)
            .render(renderer, Rect::new(16.0, 34.0, w, 30.0));
        renderer.pop_vnode();
    }
    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, proposal: SizeProposal) -> Size {
        Size { width: proposal.width.unwrap_or(200.0), height: 80.0 }
    }
}

/// Label + description + trailing control row (Setup / Settings form primitive).
#[derive(Clone)]
pub struct FormRow {
    label: String,
    description: String,
    control: Option<AnyView>,
    compiled: CompiledStyle,
    palette: TokenPalette,
}

impl FormRow {
    /// Create a form row with label and optional description.
    pub fn new(
        registry: &mut AtomRegistry,
        label: impl Into<String>,
        description: impl Into<String>,
    ) -> Self {
        let utility = Utility::new()
            .padding_y(10.0)
            .fill_token("bg")
            .inset_hairline_token("line", 1.0, 0.0);
        Self {
            label: label.into(),
            description: description.into(),
            control: None,
            compiled: registry.compile(&utility),
            palette: ruck_palette(),
        }
    }

    /// Attach a trailing control view.
    pub fn control<V: View + Clone + 'static>(mut self, view: V) -> Self {
        self.control = Some(view.erase());
        self
    }
}

impl View for FormRow {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!("FormRow is a composite view")
    }
    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "FormRow");
        Surface::new(SurfaceStyle::from_resolved(&self.compiled.resolved, &self.palette))
            .render(renderer, Rect::new(0.0, 0.0, rect.width, rect.height));
        let fg = self.palette.get("text").unwrap_or([1.0, 1.0, 1.0, 1.0]);
        let muted = self.palette.get("text-muted").unwrap_or([0.7, 0.7, 0.7, 1.0]);
        let control_w = self
            .control
            .as_ref()
            .map(|c| c.intrinsic_size(renderer, SizeProposal::new(None, Some(rect.height))).width)
            .unwrap_or(0.0);
        let text_w = (rect.width - 32.0 - control_w).max(0.0);
        Text::new(self.label.clone())
            .font_size(14.0)
            .color(fg)
            .line_clamp(1)
            .render(renderer, Rect::new(16.0, 8.0, text_w, 18.0));
        if !self.description.is_empty() {
            Text::new(self.description.clone())
                .font_size(12.0)
                .color(muted)
                .line_clamp(2)
                .render(renderer, Rect::new(16.0, 28.0, text_w, 30.0));
        }
        if let Some(control) = &self.control {
            let sz = control.intrinsic_size(renderer, SizeProposal::new(None, Some(rect.height)));
            control.render(
                renderer,
                Rect::new(
                    (rect.width - 16.0 - sz.width).max(0.0),
                    ((rect.height - sz.height) / 2.0).max(0.0),
                    sz.width.min((rect.width - 32.0).max(0.0)),
                    sz.height,
                ),
            );
        }
        renderer.pop_vnode();
    }
    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, proposal: SizeProposal) -> Size {
        Size { width: proposal.width.unwrap_or(320.0), height: 56.0 }
    }
}

/// Settings card: title, description, and utility-styled surface.
#[derive(Clone)]
pub struct SettingsCard {
    title: String,
    description: String,
    compiled: CompiledStyle,
    palette: TokenPalette,
}

impl SettingsCard {
    /// Create a settings card with title and optional description.
    pub fn new(
        registry: &mut AtomRegistry,
        title: impl Into<String>,
        description: impl Into<String>,
    ) -> Self {
        let utility = Utility::new()
            .padding(16.0)
            .gap(8.0)
            .radius(10.0)
            .fill_token("surface")
            .border_token("line", 1.0);
        Self {
            title: title.into(),
            description: description.into(),
            compiled: registry.compile(&utility),
            palette: ruck_palette(),
        }
    }
}

impl View for SettingsCard {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!("SettingsCard is a composite view")
    }
    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "SettingsCard");
        Surface::new(SurfaceStyle::from_resolved(&self.compiled.resolved, &self.palette))
            .render(renderer, Rect::new(0.0, 0.0, rect.width, rect.height));
        let p = self.compiled.resolved.padding;
        let fg = self.palette.get("text").unwrap_or([1.0, 1.0, 1.0, 1.0]);
        let muted = self.palette.get("text-muted").unwrap_or([0.7, 0.7, 0.7, 1.0]);
        let w = (rect.width - p.leading - p.trailing).max(0.0);
        Text::new(self.title.clone())
            .font_size(16.0)
            .color(fg)
            .line_clamp(1)
            .render(renderer, Rect::new(p.leading, p.top, w, 22.0));
        if !self.description.is_empty() {
            Text::new(self.description.clone())
                .font_size(12.0)
                .color(muted)
                .line_clamp(2)
                .render(renderer, Rect::new(p.leading, p.top + 26.0, w, 32.0));
        }
        renderer.pop_vnode();
    }
    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, proposal: SizeProposal) -> Size {
        Size { width: proposal.width.unwrap_or(320.0), height: 96.0 }
    }
}

/// Danger card with an inline hunk preview (destructive confirmation surface).
#[derive(Clone)]
pub struct DangerCard {
    title: String,
    description: String,
    hunk: String,
    compiled: CompiledStyle,
    palette: TokenPalette,
}

impl DangerCard {
    /// Create a danger card with an inline diff hunk preview.
    pub fn new(
        registry: &mut AtomRegistry,
        title: impl Into<String>,
        description: impl Into<String>,
        hunk: impl Into<String>,
    ) -> Self {
        let utility = Utility::new()
            .padding(16.0)
            .radius(8.0)
            .fill_token("red-bg")
            .border_token("red-line", 1.0);
        Self {
            title: title.into(),
            description: description.into(),
            hunk: hunk.into(),
            compiled: registry.compile(&utility),
            palette: ruck_palette(),
        }
    }
}

impl View for DangerCard {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!("DangerCard is a composite view")
    }
    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "DangerCard");
        Surface::new(SurfaceStyle::from_resolved(&self.compiled.resolved, &self.palette))
            .render(renderer, Rect::new(0.0, 0.0, rect.width, rect.height));
        let fg = self.palette.get("red").unwrap_or([1.0, 0.5, 0.5, 1.0]);
        let muted = self.palette.get("text-muted").unwrap_or([0.7, 0.7, 0.7, 1.0]);
        let w = (rect.width - 32.0).max(0.0);
        Text::new(self.title.clone())
            .font_size(16.0)
            .color(fg)
            .line_clamp(1)
            .render(renderer, Rect::new(16.0, 12.0, w, 22.0));
        Text::new(self.description.clone())
            .font_size(12.0)
            .color(muted)
            .line_clamp(2)
            .render(renderer, Rect::new(16.0, 36.0, w, 30.0));
        if !self.hunk.is_empty() {
            let mono = self.palette.get("red-line").unwrap_or([0.5, 0.2, 0.2, 1.0]);
            renderer.fill_rounded_rect(Rect::new(16.0, 72.0, w, (rect.height - 84.0).max(0.0)), 4.0, [0.0, 0.0, 0.0, 0.35]);
            Text::new(self.hunk.clone())
                .font_size(11.0)
                .color(mono)
                .line_clamp(4)
                .render(renderer, Rect::new(24.0, 78.0, (w - 16.0).max(0.0), (rect.height - 96.0).max(0.0)));
        }
        renderer.pop_vnode();
    }
    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, proposal: SizeProposal) -> Size {
        Size { width: proposal.width.unwrap_or(320.0), height: 160.0 }
    }
}

/// Empty-state list row with centered title and description.
#[derive(Clone)]
pub struct EmptyStatePanel {
    title: String,
    description: String,
    compiled: CompiledStyle,
    palette: TokenPalette,
}

impl EmptyStatePanel {
    /// Create an empty-state panel.
    pub fn new(
        registry: &mut AtomRegistry,
        title: impl Into<String>,
        description: impl Into<String>,
    ) -> Self {
        let utility = Utility::new().padding(24.0).radius(8.0).fill_token("surface");
        Self {
            title: title.into(),
            description: description.into(),
            compiled: registry.compile(&utility),
            palette: ruck_palette(),
        }
    }
}

impl View for EmptyStatePanel {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!("EmptyStatePanel is a composite view")
    }
    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "EmptyStatePanel");
        Surface::new(SurfaceStyle::from_resolved(&self.compiled.resolved, &self.palette))
            .render(renderer, Rect::new(0.0, 0.0, rect.width, rect.height));
        let fg = self.palette.get("text").unwrap_or([1.0, 1.0, 1.0, 1.0]);
        let muted = self.palette.get("text-muted").unwrap_or([0.7, 0.7, 0.7, 1.0]);
        let w = (rect.width - 48.0).max(0.0);
        let top = ((rect.height - 48.0) / 2.0).max(8.0);
        Text::new(self.title.clone())
            .font_size(16.0)
            .color(fg)
            .line_clamp(1)
            .render(renderer, Rect::new(24.0, top, w, 22.0));
        Text::new(self.description.clone())
            .font_size(12.0)
            .color(muted)
            .line_clamp(2)
            .render(renderer, Rect::new(24.0, top + 26.0, w, 32.0));
        renderer.pop_vnode();
    }
    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, proposal: SizeProposal) -> Size {
        Size { width: proposal.width.unwrap_or(320.0), height: 120.0 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn composites_share_interned_atoms() {
        let mut reg = AtomRegistry::new();
        let chips: Vec<StatusChip> = (0..8)
            .map(|i| {
                StatusChip::new(
                    &mut reg,
                    format!("status-{i}"),
                    if i % 2 == 0 { StatusVariant::Success } else { StatusVariant::Danger },
                )
            })
            .collect();
        let bar = AppTopbar::new(&mut reg, "Setup", "Appearance");
        // 8 unique chip atoms across both variants (12*6=72 declarations deduped) + 1 topbar fill
        assert_eq!(reg.unique_atom_count(), 9);
        assert!(chips.iter().all(|c| c.compiled().atoms.len() == 6));
        assert_eq!(bar.compiled().atoms.len(), 1);
        assert_eq!(AppTopbar::HEIGHT, 56.0);
    }

    #[test]
    fn composites_render_to_software_framebuffer() {
        let mut reg = AtomRegistry::new();
        let chip = StatusChip::new(&mut reg, "Ready", StatusVariant::Success);
        let bar = AppTopbar::new(&mut reg, "Setup", "Appearance");
        let mut renderer = cvkg_render_software::SoftwareRenderer::new(400, 120);
        let rect = Rect::new(0.0, 0.0, 400.0, 120.0);
        bar.render(&mut renderer, rect);
        chip.render(&mut renderer, Rect::new(16.0, 70.0, 90.0, 24.0));
        assert!(renderer.framebuffer().pixels().iter().any(|&px| px != 0));
    }

    #[test]
    fn app_topbar_height_is_configurable() {
        let mut reg = AtomRegistry::new();
        let default = AppTopbar::new(&mut reg, "Setup", "Appearance");
        assert_eq!(default.bar_height(), AppTopbar::HEIGHT);
        let compact = AppTopbar::new(&mut reg, "Setup", "Appearance").height(40.0);
        assert_eq!(compact.bar_height(), 40.0);
        let mut renderer = cvkg_render_software::SoftwareRenderer::new(400, 100);
        assert_eq!(
            compact.intrinsic_size(&mut renderer, SizeProposal::new(Some(400.0), None)).height,
            40.0
        );
        compact.render(&mut renderer, Rect::new(0.0, 0.0, 400.0, 40.0));
        assert!(renderer.framebuffer().pixels().iter().any(|&px| px != 0));
    }

    #[test]
    fn setup_composites_render_and_share_surface_atoms() {
        let mut reg = AtomRegistry::new();
        let metric = MetricTile::new(&mut reg, "Tasks", "12", "gold-2");
        let row = FormRow::new(&mut reg, "Theme", "Choose appearance");
        let card = SettingsCard::new(&mut reg, "Appearance", "Theme and layout");
        let danger = DangerCard::new(&mut reg, "Delete", "Removes files", "- old.rs\n+ new.rs");
        let empty = EmptyStatePanel::new(&mut reg, "Nothing here", "Add an item");
        assert_eq!(metric.compiled.atoms.len(), 4);
        assert_eq!(reg.unique_atom_count(), 12);
        let mut renderer = cvkg_render_software::SoftwareRenderer::new(360, 600);
        let w = 360.0;
        metric.render(&mut renderer, Rect::new(0.0, 0.0, w, 80.0));
        row.render(&mut renderer, Rect::new(0.0, 84.0, w, 56.0));
        card.render(&mut renderer, Rect::new(0.0, 144.0, w, 96.0));
        danger.render(&mut renderer, Rect::new(0.0, 244.0, w, 160.0));
        empty.render(&mut renderer, Rect::new(0.0, 408.0, w, 120.0));
        assert!(renderer.framebuffer().pixels().iter().any(|&px| px != 0));
    }
}
