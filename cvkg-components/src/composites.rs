//! Proof composites built solely from utility atoms, semantic tokens, and `Surface`.
//!
//! Demonstrates the utility-first / atomic / native-foundation stack:
//! `Utility` declarations -> `AtomRegistry` (dedupe) -> `ResolvedStyle` ->
//! native Taffy constraints + renderer draw primitives.

use crate::HStack;
use crate::primitive::Text;
use crate::surface::{Surface, SurfaceStyle};
use cvkg_core::layout::SizeProposal;
use cvkg_core::{AnyView, Never, Rect, Renderer, Size, View};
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
    pub fn new(
        registry: &mut AtomRegistry,
        label: impl Into<String>,
        variant: StatusVariant,
    ) -> Self {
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
        let fg = self.palette.get(fg_token).unwrap_or([1.0, 1.0, 1.0, 1.0]);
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
    pub fn new(
        registry: &mut AtomRegistry,
        crumb: impl Into<String>,
        title: impl Into<String>,
    ) -> Self {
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
        let line = self.palette.get("line").unwrap_or([0.2, 0.2, 0.2, 1.0]);
        renderer.fill_rect(
            Rect::new(0.0, (rect.height - 1.0).max(0.0), rect.width, 1.0),
            line,
        );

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
                .render(
                    renderer,
                    Rect::new(16.0, ((h - 24.0) / 2.0 + 6.0).min(h - 24.0), text_w, 24.0),
                );
        } else {
            // Compact mode: title only, vertically centered.
            Text::new(self.title.clone())
                .font_size(18.0)
                .color(fg)
                .truncate(true)
                .render(
                    renderer,
                    Rect::new(16.0, ((h - 24.0) / 2.0).max(0.0), text_w, 24.0),
                );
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
                Rect::new(
                    rect.width - 16.0 - w,
                    (rect.height - sz.height).max(0.0) / 2.0,
                    w,
                    sz.height,
                ),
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
        Surface::new(SurfaceStyle::from_resolved(
            &self.compiled.resolved,
            &self.palette,
        ))
        .render(renderer, Rect::new(0.0, 0.0, rect.width, rect.height));
        let muted = self
            .palette
            .get("text-muted")
            .unwrap_or([0.7, 0.7, 0.7, 1.0]);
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
        Size {
            width: proposal.width.unwrap_or(200.0),
            height: 80.0,
        }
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
        Surface::new(SurfaceStyle::from_resolved(
            &self.compiled.resolved,
            &self.palette,
        ))
        .render(renderer, Rect::new(0.0, 0.0, rect.width, rect.height));
        let fg = self.palette.get("text").unwrap_or([1.0, 1.0, 1.0, 1.0]);
        let muted = self
            .palette
            .get("text-muted")
            .unwrap_or([0.7, 0.7, 0.7, 1.0]);
        let control_w = self
            .control
            .as_ref()
            .map(|c| {
                c.intrinsic_size(renderer, SizeProposal::new(None, Some(rect.height)))
                    .width
            })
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
        Size {
            width: proposal.width.unwrap_or(320.0),
            height: 56.0,
        }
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
        Surface::new(SurfaceStyle::from_resolved(
            &self.compiled.resolved,
            &self.palette,
        ))
        .render(renderer, Rect::new(0.0, 0.0, rect.width, rect.height));
        let p = self.compiled.resolved.padding;
        let fg = self.palette.get("text").unwrap_or([1.0, 1.0, 1.0, 1.0]);
        let muted = self
            .palette
            .get("text-muted")
            .unwrap_or([0.7, 0.7, 0.7, 1.0]);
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
        Size {
            width: proposal.width.unwrap_or(320.0),
            height: 96.0,
        }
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
        Surface::new(SurfaceStyle::from_resolved(
            &self.compiled.resolved,
            &self.palette,
        ))
        .render(renderer, Rect::new(0.0, 0.0, rect.width, rect.height));
        let fg = self.palette.get("red").unwrap_or([1.0, 0.5, 0.5, 1.0]);
        let muted = self
            .palette
            .get("text-muted")
            .unwrap_or([0.7, 0.7, 0.7, 1.0]);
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
            renderer.fill_rounded_rect(
                Rect::new(16.0, 72.0, w, (rect.height - 84.0).max(0.0)),
                4.0,
                [0.0, 0.0, 0.0, 0.35],
            );
            Text::new(self.hunk.clone())
                .font_size(11.0)
                .color(mono)
                .line_clamp(4)
                .render(
                    renderer,
                    Rect::new(
                        24.0,
                        78.0,
                        (w - 16.0).max(0.0),
                        (rect.height - 96.0).max(0.0),
                    ),
                );
        }
        renderer.pop_vnode();
    }
    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, proposal: SizeProposal) -> Size {
        Size {
            width: proposal.width.unwrap_or(320.0),
            height: 160.0,
        }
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
        let utility = Utility::new()
            .padding(24.0)
            .radius(8.0)
            .fill_token("surface");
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
        Surface::new(SurfaceStyle::from_resolved(
            &self.compiled.resolved,
            &self.palette,
        ))
        .render(renderer, Rect::new(0.0, 0.0, rect.width, rect.height));
        let fg = self.palette.get("text").unwrap_or([1.0, 1.0, 1.0, 1.0]);
        let muted = self
            .palette
            .get("text-muted")
            .unwrap_or([0.7, 0.7, 0.7, 1.0]);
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
        Size {
            width: proposal.width.unwrap_or(320.0),
            height: 120.0,
        }
    }
}

/// Segmented pill tab strip with active selection.
#[derive(Clone)]
pub struct PillTabs {
    tabs: Vec<String>,
    active: usize,
    compiled: CompiledStyle,
    palette: TokenPalette,
}

impl PillTabs {
    /// Create a tab strip from labels; index 0 is active by default.
    pub fn new(registry: &mut AtomRegistry, tabs: Vec<impl Into<String>>) -> Self {
        let utility = Utility::new()
            .padding(4.0)
            .radius(8.0)
            .fill_token("surface")
            .border_token("line", 1.0);
        Self {
            tabs: tabs.into_iter().map(Into::into).collect(),
            active: 0,
            compiled: registry.compile(&utility),
            palette: ruck_palette(),
        }
    }

    /// Select the active tab (clamped).
    pub fn active(mut self, index: usize) -> Self {
        self.active = index.min(self.tabs.len().saturating_sub(1));
        self
    }
}

impl View for PillTabs {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!("PillTabs is a composite view")
    }
    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "PillTabs");
        Surface::new(SurfaceStyle::from_resolved(
            &self.compiled.resolved,
            &self.palette,
        ))
        .render(renderer, Rect::new(0.0, 0.0, rect.width, rect.height));
        if !self.tabs.is_empty() {
            let slot = (rect.width - 8.0) / self.tabs.len() as f32;
            let fg = self.palette.get("text").unwrap_or([1.0, 1.0, 1.0, 1.0]);
            let muted = self
                .palette
                .get("text-muted")
                .unwrap_or([0.7, 0.7, 0.7, 1.0]);
            let gold = self.palette.get("gold-2").unwrap_or([0.9, 0.8, 0.4, 1.0]);
            for (i, label) in self.tabs.iter().enumerate() {
                let x = 4.0 + slot * i as f32;
                if i == self.active {
                    renderer.fill_rounded_rect(
                        Rect::new(x, 4.0, slot.max(0.0), (rect.height - 8.0).max(0.0)),
                        6.0,
                        [0.12, 0.12, 0.14, 1.0],
                    );
                    renderer.fill_rect(
                        Rect::new(x + 4.0, rect.height - 6.0, (slot - 8.0).max(0.0), 2.0),
                        gold,
                    );
                }
                Text::new(label.clone())
                    .font_size(12.0)
                    .color(if i == self.active { fg } else { muted })
                    .line_clamp(1)
                    .render(
                        renderer,
                        Rect::new(
                            x + 8.0,
                            ((rect.height - 18.0) / 2.0).max(0.0),
                            (slot - 16.0).max(0.0),
                            18.0,
                        ),
                    );
            }
        }
        renderer.pop_vnode();
    }
    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, proposal: SizeProposal) -> Size {
        Size {
            width: proposal.width.unwrap_or(320.0),
            height: 36.0,
        }
    }
}

/// Label + description + toggle switch row.
#[derive(Clone)]
pub struct ToggleRow {
    label: String,
    description: String,
    checked: bool,
    compiled: CompiledStyle,
    palette: TokenPalette,
}

impl ToggleRow {
    /// Create a toggle row.
    pub fn new(
        registry: &mut AtomRegistry,
        label: impl Into<String>,
        description: impl Into<String>,
        checked: bool,
    ) -> Self {
        let utility = Utility::new()
            .padding(12.0)
            .fill_token("bg")
            .inset_hairline_token("line", 1.0, 0.0);
        Self {
            label: label.into(),
            description: description.into(),
            checked,
            compiled: registry.compile(&utility),
            palette: ruck_palette(),
        }
    }
}

impl View for ToggleRow {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!("ToggleRow is a composite view")
    }
    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "ToggleRow");
        Surface::new(SurfaceStyle::from_resolved(
            &self.compiled.resolved,
            &self.palette,
        ))
        .render(renderer, Rect::new(0.0, 0.0, rect.width, rect.height));
        let fg = self.palette.get("text").unwrap_or([1.0, 1.0, 1.0, 1.0]);
        let muted = self
            .palette
            .get("text-muted")
            .unwrap_or([0.7, 0.7, 0.7, 1.0]);
        let track = if self.checked {
            self.palette
                .get("green-line")
                .unwrap_or([0.2, 0.5, 0.3, 1.0])
        } else {
            self.palette
                .get("line-strong")
                .unwrap_or([0.3, 0.3, 0.3, 1.0])
        };
        let w = (rect.width - 80.0).max(0.0);
        Text::new(self.label.clone())
            .font_size(14.0)
            .color(fg)
            .line_clamp(1)
            .render(renderer, Rect::new(16.0, 8.0, w, 18.0));
        if !self.description.is_empty() {
            Text::new(self.description.clone())
                .font_size(12.0)
                .color(muted)
                .line_clamp(1)
                .render(renderer, Rect::new(16.0, 28.0, w, 16.0));
        }
        let tx = rect.width - 52.0;
        let ty = ((rect.height - 20.0) / 2.0).max(0.0);
        renderer.fill_rounded_rect(Rect::new(tx, ty, 36.0, 20.0), 10.0, track);
        let kx = if self.checked { tx + 18.0 } else { tx + 2.0 };
        renderer.fill_rounded_rect(
            Rect::new(kx, ty + 2.0, 16.0, 16.0),
            8.0,
            [1.0, 1.0, 1.0, 1.0],
        );
        renderer.pop_vnode();
    }
    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, proposal: SizeProposal) -> Size {
        Size {
            width: proposal.width.unwrap_or(320.0),
            height: 52.0,
        }
    }
}

/// Grid of semantic color swatches with labels.
#[derive(Clone)]
pub struct ThemeSwatchGrid {
    swatches: Vec<(String, [f32; 4])>,
    columns: usize,
    compiled: CompiledStyle,
    palette: TokenPalette,
}

impl ThemeSwatchGrid {
    /// Create a swatch grid from `(name, rgba)` pairs.
    pub fn new(
        registry: &mut AtomRegistry,
        swatches: Vec<(String, [f32; 4])>,
        columns: usize,
    ) -> Self {
        let utility = Utility::new()
            .padding(12.0)
            .radius(8.0)
            .fill_token("surface");
        Self {
            swatches,
            columns: columns.max(1),
            compiled: registry.compile(&utility),
            palette: ruck_palette(),
        }
    }
}

impl View for ThemeSwatchGrid {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!("ThemeSwatchGrid is a composite view")
    }
    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "ThemeSwatchGrid");
        Surface::new(SurfaceStyle::from_resolved(
            &self.compiled.resolved,
            &self.palette,
        ))
        .render(renderer, Rect::new(0.0, 0.0, rect.width, rect.height));
        let cols = self.columns as f32;
        let cell_w = (rect.width - 24.0) / cols;
        let fg = self
            .palette
            .get("text-muted")
            .unwrap_or([0.7, 0.7, 0.7, 1.0]);
        for (i, (name, color)) in self.swatches.iter().enumerate() {
            let col = (i as f32) % cols;
            let row = (i as f32 / cols).floor();
            let x = 12.0 + col * cell_w;
            let y = 12.0 + row * 48.0;
            renderer.fill_rounded_rect(Rect::new(x, y, (cell_w - 8.0).max(0.0), 24.0), 4.0, *color);
            Text::new(name.clone())
                .font_size(10.0)
                .color(fg)
                .line_clamp(1)
                .render(
                    renderer,
                    Rect::new(x, y + 26.0, (cell_w - 8.0).max(0.0), 14.0),
                );
        }
        renderer.pop_vnode();
    }
    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, proposal: SizeProposal) -> Size {
        let rows = self.swatches.len().div_ceil(self.columns).max(1) as f32;
        Size {
            width: proposal.width.unwrap_or(320.0),
            height: 24.0 + rows * 48.0,
        }
    }
}

/// Vertical setup navigation with active item highlight.
#[derive(Clone)]
pub struct SetupNav {
    items: Vec<String>,
    active: usize,
    compiled: CompiledStyle,
    palette: TokenPalette,
}

impl SetupNav {
    /// Create a vertical nav from item labels.
    pub fn new(registry: &mut AtomRegistry, items: Vec<impl Into<String>>) -> Self {
        let utility = Utility::new()
            .padding(8.0)
            .fill_token("surface")
            .inset_hairline_token("line", 1.0, 0.0);
        Self {
            items: items.into_iter().map(Into::into).collect(),
            active: 0,
            compiled: registry.compile(&utility),
            palette: ruck_palette(),
        }
    }

    /// Set the active item index.
    pub fn active(mut self, index: usize) -> Self {
        self.active = index.min(self.items.len().saturating_sub(1));
        self
    }
}

impl View for SetupNav {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!("SetupNav is a composite view")
    }
    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "SetupNav");
        Surface::new(SurfaceStyle::from_resolved(
            &self.compiled.resolved,
            &self.palette,
        ))
        .render(renderer, Rect::new(0.0, 0.0, rect.width, rect.height));
        let fg = self.palette.get("text").unwrap_or([1.0, 1.0, 1.0, 1.0]);
        let muted = self
            .palette
            .get("text-muted")
            .unwrap_or([0.7, 0.7, 0.7, 1.0]);
        let gold = self.palette.get("gold-2").unwrap_or([0.9, 0.8, 0.4, 1.0]);
        for (i, label) in self.items.iter().enumerate() {
            let y = 8.0 + i as f32 * 36.0;
            if i == self.active {
                renderer.fill_rounded_rect(
                    Rect::new(8.0, y, (rect.width - 16.0).max(0.0), 30.0),
                    6.0,
                    [0.12, 0.12, 0.14, 1.0],
                );
                renderer.fill_rect(Rect::new(8.0, y + 6.0, 2.0, 18.0), gold);
            }
            Text::new(label.clone())
                .font_size(13.0)
                .color(if i == self.active { fg } else { muted })
                .line_clamp(1)
                .render(
                    renderer,
                    Rect::new(20.0, y + 6.0, (rect.width - 32.0).max(0.0), 18.0),
                );
        }
        renderer.pop_vnode();
    }
    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, proposal: SizeProposal) -> Size {
        Size {
            width: proposal.width.unwrap_or(180.0),
            height: 16.0 + self.items.len() as f32 * 36.0,
        }
    }
}

/// Keystone-style dock with inset geometry, active pip, and fixed hit targets.
#[derive(Clone)]
pub struct KeystoneDock {
    items: Vec<String>,
    active: usize,
    compiled: CompiledStyle,
    palette: TokenPalette,
}

impl KeystoneDock {
    /// Fixed target size per dock item.
    pub const TARGET: f32 = 44.0;

    /// Create a dock from item labels (used as accessible hints).
    pub fn new(registry: &mut AtomRegistry, items: Vec<impl Into<String>>) -> Self {
        let utility = Utility::new()
            .padding(6.0)
            .radius(12.0)
            .fill_token("surface")
            .inset_hairline_token("line-strong", 1.0, 1.0)
            .shadow([0.0, 0.0, 0.0, 0.45], 2.0, 8.0, 0.0);
        Self {
            items: items.into_iter().map(Into::into).collect(),
            active: 0,
            compiled: registry.compile(&utility),
            palette: ruck_palette(),
        }
    }

    /// Select the active dock item.
    pub fn active(mut self, index: usize) -> Self {
        self.active = index.min(self.items.len().saturating_sub(1));
        self
    }

    /// Local hit rect for item `index`. Convert to world coordinates with
    /// `Renderer::world_rect(...)` when dispatching custom pointer hit tests.
    pub fn hit_target(&self, index: usize, dock_rect: Rect) -> Option<Rect> {
        if index >= self.items.len() {
            return None;
        }
        let total_w = self.items.len() as f32 * Self::TARGET + 12.0;
        let start_x = dock_rect.x + (dock_rect.width - total_w).max(0.0) / 2.0;
        Some(Rect::new(
            start_x + index as f32 * Self::TARGET,
            dock_rect.y + 6.0,
            Self::TARGET,
            Self::TARGET,
        ))
    }
}

impl View for KeystoneDock {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!("KeystoneDock is a composite view")
    }
    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "KeystoneDock");
        Surface::new(SurfaceStyle::from_resolved(
            &self.compiled.resolved,
            &self.palette,
        ))
        .render(renderer, Rect::new(0.0, 0.0, rect.width, rect.height));
        let gold = self.palette.get("gold-2").unwrap_or([0.9, 0.8, 0.4, 1.0]);
        let muted = self
            .palette
            .get("line-strong")
            .unwrap_or([0.3, 0.3, 0.3, 1.0]);
        let total_w = self.items.len() as f32 * Self::TARGET + 12.0;
        let start_x = (rect.width - total_w).max(0.0) / 2.0;
        for (i, label) in self.items.iter().enumerate() {
            let x = start_x + i as f32 * Self::TARGET + 6.0;
            renderer.fill_rounded_rect(
                Rect::new(x, 6.0, Self::TARGET - 4.0, Self::TARGET),
                8.0,
                if i == self.active {
                    [0.18, 0.16, 0.12, 1.0]
                } else {
                    [0.10, 0.10, 0.12, 1.0]
                },
            );
            renderer.register_a11y("button", label);
            if i == self.active {
                renderer.fill_rounded_rect(Rect::new(x + 16.0, 46.0, 8.0, 3.0), 1.5, gold);
            } else {
                renderer.fill_rect(Rect::new(x + 18.0, 47.0, 4.0, 2.0), muted);
            }
        }
        renderer.pop_vnode();
    }
    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, proposal: SizeProposal) -> Size {
        let w = self.items.len() as f32 * Self::TARGET + 24.0;
        Size {
            width: proposal.width.unwrap_or(w).min(w),
            height: 56.0,
        }
    }
}

/// Setup shell: topbar + side nav + content pane (composite of composites).
#[derive(Clone)]
pub struct SetupShell {
    topbar: AppTopbar,
    nav: SetupNav,
    content: Option<AnyView>,
    nav_width: f32,
    palette: TokenPalette,
}

impl SetupShell {
    /// Create a setup shell with crumb, title, nav items, and no content yet.
    pub fn new(
        registry: &mut AtomRegistry,
        crumb: impl Into<String>,
        title: impl Into<String>,
        nav_items: Vec<impl Into<String>>,
    ) -> Self {
        Self {
            topbar: AppTopbar::new(registry, crumb, title),
            nav: SetupNav::new(registry, nav_items),
            content: None,
            nav_width: 180.0,
            palette: ruck_palette(),
        }
    }

    /// Configure the topbar height.
    pub fn topbar_height(mut self, height: f32) -> Self {
        self.topbar = self.topbar.height(height);
        self
    }

    /// Configure the side nav width.
    pub fn nav_width(mut self, width: f32) -> Self {
        self.nav_width = width.max(0.0);
        self
    }

    /// Select the active nav item.
    pub fn active_nav(mut self, index: usize) -> Self {
        self.nav = self.nav.active(index);
        self
    }

    /// Place content in the right pane.
    pub fn content<V: View + Clone + 'static>(mut self, view: V) -> Self {
        self.content = Some(view.erase());
        self
    }
}

impl View for SetupShell {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!("SetupShell is a composite view")
    }
    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "SetupShell");
        let bar_h = self.topbar.bar_height().min(rect.height);
        self.topbar
            .render(renderer, Rect::new(0.0, 0.0, rect.width, bar_h));
        let nav_w = self.nav_width.min(rect.width);
        let body_h = (rect.height - bar_h).max(0.0);
        self.nav
            .render(renderer, Rect::new(0.0, bar_h, nav_w, body_h));
        let bg = self.palette.get("bg").unwrap_or([0.05, 0.05, 0.06, 1.0]);
        renderer.fill_rect(
            Rect::new(nav_w, bar_h, (rect.width - nav_w).max(0.0), body_h),
            bg,
        );
        if let Some(content) = &self.content {
            content.render(
                renderer,
                Rect::new(nav_w, bar_h, (rect.width - nav_w).max(0.0), body_h),
            );
        }
        renderer.pop_vnode();
    }
    fn intrinsic_size(&self, renderer: &mut dyn Renderer, proposal: SizeProposal) -> Size {
        let content_h = self
            .content
            .as_ref()
            .map(|c| {
                c.intrinsic_size(
                    renderer,
                    SizeProposal::new(Some(proposal.width.unwrap_or(800.0) - self.nav_width), None),
                )
                .height
            })
            .unwrap_or(0.0);
        Size {
            width: proposal.width.unwrap_or(800.0),
            height: (self.topbar.bar_height() + content_h).max(self.topbar.bar_height()),
        }
    }
}

/// Key contract for an IDE completion popup (`Tab / ↑↓ / Esc`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CompletionAction {
    Accept,
    MoveUp,
    MoveDown,
    Dismiss,
    None,
}

/// Resolve a key string against the completion popup contract.
pub fn completion_action_for_key(key: &str) -> CompletionAction {
    match key {
        "Tab" | "Enter" => CompletionAction::Accept,
        "ArrowUp" | "Up" => CompletionAction::MoveUp,
        "ArrowDown" | "Down" => CompletionAction::MoveDown,
        "Escape" | "Esc" => CompletionAction::Dismiss,
        _ => CompletionAction::None,
    }
}

/// IDE completion popup with ghost text and selectable suggestion rows.
#[derive(Clone)]
pub struct CompletionPopup {
    suggestions: Vec<String>,
    selected: usize,
    ghost_text: String,
    compiled: CompiledStyle,
    palette: TokenPalette,
}

impl CompletionPopup {
    /// Create a popup over `suggestions`; `ghost_text` is the inline hint.
    pub fn new(
        registry: &mut AtomRegistry,
        suggestions: Vec<impl Into<String>>,
        ghost_text: impl Into<String>,
    ) -> Self {
        let utility = Utility::new()
            .padding(6.0)
            .radius(6.0)
            .fill_token("surface")
            .border_token("line-strong", 1.0)
            .shadow([0.0, 0.0, 0.0, 0.4], 4.0, 8.0, 0.0);
        Self {
            suggestions: suggestions.into_iter().map(Into::into).collect(),
            selected: 0,
            ghost_text: ghost_text.into(),
            compiled: registry.compile(&utility),
            palette: ruck_palette(),
        }
    }

    /// Currently selected suggestion index.
    pub fn selected(&self) -> usize {
        self.selected
    }

    /// Apply the Tab / ↑↓ / Esc contract; returns the action performed.
    pub fn apply_key(&mut self, key: &str) -> CompletionAction {
        let action = completion_action_for_key(key);
        if self.suggestions.is_empty() {
            return if action == CompletionAction::Dismiss {
                action
            } else {
                CompletionAction::None
            };
        }
        match action {
            CompletionAction::MoveUp => {
                self.selected = if self.selected == 0 {
                    self.suggestions.len() - 1
                } else {
                    self.selected - 1
                };
            }
            CompletionAction::MoveDown => {
                self.selected = (self.selected + 1) % self.suggestions.len();
            }
            _ => {}
        }
        action
    }

    /// Text of the currently selected suggestion.
    pub fn selected_text(&self) -> Option<&str> {
        self.suggestions.get(self.selected).map(String::as_str)
    }
}

impl View for CompletionPopup {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!("CompletionPopup is a composite view")
    }
    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "CompletionPopup");
        Surface::new(SurfaceStyle::from_resolved(
            &self.compiled.resolved,
            &self.palette,
        ))
        .render(renderer, Rect::new(0.0, 0.0, rect.width, rect.height));
        let muted = self
            .palette
            .get("text-muted")
            .unwrap_or([0.7, 0.7, 0.7, 1.0]);
        let fg = self.palette.get("text").unwrap_or([1.0, 1.0, 1.0, 1.0]);
        let gold = self.palette.get("gold-2").unwrap_or([0.9, 0.8, 0.4, 1.0]);
        let row_h = crate::theme::density_scale(22.0);
        // Inline ghost text on first row.
        Text::new(self.ghost_text.clone())
            .font_size(12.0)
            .color(muted)
            .line_clamp(1)
            .render(
                renderer,
                Rect::new(10.0, 6.0, (rect.width - 20.0).max(0.0), row_h),
            );
        for (i, item) in self.suggestions.iter().enumerate() {
            let y = 6.0 + (i + 1) as f32 * row_h;
            if y + row_h > rect.height {
                break;
            }
            if i == self.selected {
                renderer.fill_rounded_rect(
                    Rect::new(6.0, y, (rect.width - 12.0).max(0.0), row_h),
                    4.0,
                    [0.16, 0.14, 0.10, 1.0],
                );
                renderer.fill_rect(Rect::new(6.0, y, 2.0, row_h), gold);
            }
            Text::new(item.clone())
                .font_size(12.0)
                .color(fg)
                .line_clamp(1)
                .render(
                    renderer,
                    Rect::new(12.0, y + 2.0, (rect.width - 24.0).max(0.0), row_h - 4.0),
                );
        }
        renderer.pop_vnode();
    }
    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, proposal: SizeProposal) -> Size {
        let rows = self.suggestions.len() + 1;
        Size {
            width: proposal.width.unwrap_or(280.0),
            height: 12.0 + rows as f32 * 22.0,
        }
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
                    if i % 2 == 0 {
                        StatusVariant::Success
                    } else {
                        StatusVariant::Danger
                    },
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
            compact
                .intrinsic_size(&mut renderer, SizeProposal::new(Some(400.0), None))
                .height,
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

    #[test]
    fn nav_dock_tabs_and_swatches_render() {
        let mut reg = AtomRegistry::new();
        let tabs = PillTabs::new(&mut reg, vec!["General", "Theme", "Advanced"]).active(1);
        let toggle = ToggleRow::new(&mut reg, "Reduced motion", "Minimize animation", true);
        let swatches = ThemeSwatchGrid::new(
            &mut reg,
            vec![
                ("gold-2".into(), [0.9, 0.8, 0.4, 1.0]),
                ("green".into(), [0.5, 0.8, 0.6, 1.0]),
            ],
            2,
        );
        let nav = SetupNav::new(&mut reg, vec!["Appearance", "Shortcuts", "Storage"]).active(2);
        let dock = KeystoneDock::new(&mut reg, vec!["Home", "Setup", "Tools"]).active(1);
        let dock_rect = Rect::new(0.0, 500.0, 300.0, 56.0);
        let hit = dock.hit_target(1, dock_rect).expect("dock hit target");
        assert_eq!(hit.width, KeystoneDock::TARGET);
        assert_eq!(hit.height, KeystoneDock::TARGET);
        assert!(dock.hit_target(9, dock_rect).is_none());

        let mut renderer = cvkg_render_software::SoftwareRenderer::new(360, 560);
        tabs.render(&mut renderer, Rect::new(0.0, 0.0, 360.0, 36.0));
        toggle.render(&mut renderer, Rect::new(0.0, 40.0, 360.0, 52.0));
        swatches.render(&mut renderer, Rect::new(0.0, 96.0, 360.0, 120.0));
        nav.render(&mut renderer, Rect::new(0.0, 220.0, 180.0, 120.0));
        dock.render(&mut renderer, dock_rect);
        assert!(renderer.framebuffer().pixels().iter().any(|&px| px != 0));
    }

    #[test]
    fn setup_shell_and_completion_popup() {
        let mut reg = AtomRegistry::new();
        let mut popup = CompletionPopup::new(&mut reg, vec!["alpha", "beta", "gamma"], "a…");
        assert_eq!(popup.selected_text(), Some("alpha"));
        assert_eq!(popup.apply_key("ArrowDown"), CompletionAction::MoveDown);
        assert_eq!(popup.selected_text(), Some("beta"));
        assert_eq!(popup.apply_key("ArrowUp"), CompletionAction::MoveUp);
        assert_eq!(popup.selected_text(), Some("alpha"));
        assert_eq!(popup.apply_key("Tab"), CompletionAction::Accept);
        assert_eq!(popup.apply_key("Esc"), CompletionAction::Dismiss);

        let shell = SetupShell::new(&mut reg, "Setup", "Appearance", vec!["General", "Theme"])
            .topbar_height(64.0)
            .active_nav(1)
            .content(popup.clone());
        let mut renderer = cvkg_render_software::SoftwareRenderer::new(600, 300);
        shell.render(&mut renderer, Rect::new(0.0, 0.0, 600.0, 300.0));
        assert_eq!(
            shell
                .intrinsic_size(&mut renderer, SizeProposal::new(Some(600.0), None))
                .height,
            64.0 + 100.0
        );
        assert!(renderer.framebuffer().pixels().iter().any(|&px| px != 0));
    }
}
