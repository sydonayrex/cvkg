use crate::integration::{CompanionBundle, WorldSpaceConfig};
use crate::theme;
use crate::{FONT_SM, FONT_XS, FontWeight, Orientation, SPACE_SM, SPACE_XS};
use cvkg_core::layout::{LayoutCache, LayoutView, SizeProposal};
use cvkg_core::{BidiDirection, Never, Rect, Renderer, Size, View};
use cvkg_runic_text as runic;
use std::sync::Arc;

/// Text view for displaying strings
#[derive(Clone)]
pub struct Text {
    pub(crate) content: String,
    pub(crate) font_size: f32,
    pub(crate) font_weight: FontWeight,
    pub(crate) color: [f32; 4],
    pub(crate) direction: BidiDirection,
    /// Wrap lines to the available layout width (default true).
    pub(crate) wrap: bool,
    /// Single-line ellipsis truncation when the text exceeds the width.
    pub(crate) truncate: bool,
    /// Maximum number of lines before clipping with an ellipsis.
    pub(crate) line_clamp: Option<usize>,
    /// Horizontal alignment within the available width.
    pub(crate) text_align: runic::TextAlign,
    /// Extra letter spacing in pixels.
    pub(crate) letter_spacing: f32,
    /// Optional line-height multiple (e.g. 1.4).
    pub(crate) line_height: Option<f32>,
    /// Optional font family override (e.g. `Noto Sans Mono`).
    pub(crate) family: Option<String>,
    /// VDOM companion bundle — ARIA text semantics.
    pub companions: CompanionBundle,
    /// Optional 3D world-space placement.
    pub world: WorldSpaceConfig,
}

impl Text {
    /// Create a new Text component with the given content.
    /// Default color is theme::text() (adaptive to light/dark mode).
    pub fn new(content: impl Into<String>) -> Self {
        let content_str = content.into();
        Self {
            content: content_str.clone(),
            font_size: 14.0,
            font_weight: FontWeight::Regular,
            color: theme::text(),
            direction: BidiDirection::Auto,
            wrap: true,
            truncate: false,
            line_clamp: None,
            text_align: runic::TextAlign::Start,
            letter_spacing: 0.0,
            line_height: None,
            family: None,
            companions: CompanionBundle::focusable()
                .with_role("text")
                .with_label(content_str),
            world: WorldSpaceConfig::default(),
        }
    }

    pub fn direction(mut self, direction: BidiDirection) -> Self {
        self.direction = direction;
        self
    }

    pub fn is_rtl(&self) -> bool {
        self.direction.is_rtl(&self.content)
    }

    pub fn font_size(mut self, size: f32) -> Self {
        self.font_size = size;
        self
    }

    /// Enable or disable wrapping to the available width (default: true).
    pub fn wrap(mut self, wrap: bool) -> Self {
        self.wrap = wrap;
        self
    }

    /// Truncate to a single line with an ellipsis when width is exceeded.
    pub fn truncate(mut self, truncate: bool) -> Self {
        self.truncate = truncate;
        if truncate {
            self.wrap = false;
        }
        self
    }

    /// Create text directly from a utility-first declaration and token palette.
    pub fn from_utility(
        content: impl Into<String>,
        utility: &cvkg_layout::Utility,
        palette: &cvkg_layout::TokenPalette,
    ) -> Self {
        Self::from_resolved(content, &utility.resolve(), palette)
    }

    /// Create text from resolved atomic utilities and a token palette.
    pub fn from_resolved(
        content: impl Into<String>,
        resolved: &cvkg_layout::ResolvedStyle,
        palette: &cvkg_layout::TokenPalette,
    ) -> Self {
        let mut out = Self::new(content);
        if let Some(color) = palette.get("text") {
            out = out.color(color);
        }
        if let Some(lines) = resolved.line_clamp {
            out = out.line_clamp(lines);
        }
        out
    }

    /// Clamp text to at most `lines` lines, appending an ellipsis on overflow.
    pub fn line_clamp(mut self, lines: usize) -> Self {
        self.line_clamp = Some(lines.max(1));
        self.wrap = true;
        self
    }

    /// Set horizontal alignment within the layout bounds.
    pub fn text_align(mut self, align: runic::TextAlign) -> Self {
        self.text_align = align;
        self
    }

    /// Set extra letter spacing in pixels.
    pub fn letter_spacing(mut self, spacing: f32) -> Self {
        self.letter_spacing = spacing;
        self
    }

    /// Set line-height as a multiple of the font size.
    pub fn line_height(mut self, multiple: f32) -> Self {
        self.line_height = Some(multiple);
        self
    }

    /// Set the font family explicitly.
    pub fn family(mut self, family: impl Into<String>) -> Self {
        self.family = Some(family.into());
        self
    }

    /// Use the bundled monospace face (Noto Sans Mono).
    pub fn monospace(mut self) -> Self {
        self.family = Some("Noto Sans Mono".to_string());
        self
    }

    /// Apply a raw font weight (100-900).
    pub fn weight(mut self, weight: u16) -> Self {
        self.font_weight = if weight >= 600 {
            FontWeight::Bold
        } else {
            FontWeight::Regular
        };
        self
    }

    pub fn color(mut self, color: [f32; 4]) -> Self {
        self.color = color;
        self
    }

    pub fn theme_color(mut self, key: &str) -> Self {
        self.color = theme::color(key);
        self
    }

    pub fn font_weight(mut self, weight: FontWeight) -> Self {
        self.font_weight = weight;
        self
    }

    pub fn bold(self) -> Self {
        self.font_weight(FontWeight::Bold)
    }

    /// Opt this text into 3D world-space rendering.
    pub fn world(mut self, config: WorldSpaceConfig) -> Self {
        self.world = config;
        self
    }

    /// Apply a complete TextStyle from cvkg-runic-text.
    /// This sets font_size, font_weight, and color from the style.
    /// The existing raw-`f32` modifiers (`.font_size()`, `.color()`) can still be used
    /// after `.text_style()` to override individual fields.
    pub fn text_style(mut self, style: runic::TextStyle) -> Self {
        self.font_size = style.font_size;
        self.color = [
            style.color[0] as f32 / 255.0,
            style.color[1] as f32 / 255.0,
            style.color[2] as f32 / 255.0,
            style.color[3] as f32 / 255.0,
        ];
        self.font_weight = match style.weight.0 {
            0..=300 => FontWeight::Regular,
            301..=600 => FontWeight::Regular,
            _ => FontWeight::Bold,
        };
        self
    }
}

/// Layout measurement uses the shared text engine so flexbox sizing and the
/// renderer both reflect user-registered custom fonts.
impl Text {
    fn runic_style(&self) -> runic::TextStyle {
        let default_family;
        let family = match &self.family {
            Some(f) => f.as_str(),
            None => {
                default_family = runic::effective_default_family();
                default_family.as_str()
            }
        };
        let mut style = runic::TextStyle::new(family, self.font_size);
        if let FontWeight::Bold = self.font_weight {
            style = style.with_weight(700);
        }
        style.color = [
            (self.color[0] * 255.0) as u8,
            (self.color[1] * 255.0) as u8,
            (self.color[2] * 255.0) as u8,
            (self.color[3] * 255.0) as u8,
        ];
        style.letter_spacing = self.letter_spacing;
        if let Some(multiple) = self.line_height {
            style = style.with_line_height_multiple(multiple);
        }
        style
    }

    fn overflow_mode(&self) -> runic::TextOverflow {
        if self.truncate {
            runic::TextOverflow::Ellipsis
        } else {
            runic::TextOverflow::Clip
        }
    }

    /// Effective text content after single-line or line-clamped ellipsis truncation.
    fn display_text(&self, max_width: Option<f32>) -> String {
        let clamp_lines = self.line_clamp.or_else(|| self.truncate.then_some(1));
        let Some(max_width) = max_width.filter(|w| *w > 0.0) else {
            return self.content.clone();
        };
        let style = self.runic_style();
        let measure = |text: &str| -> f32 {
            let span = runic::TextSpan::new(text, style.clone());
            runic::with_shared_engine(|engine| {
                engine
                    .shape_layout(
                        &[span],
                        None,
                        runic::TextAlign::Start,
                        runic::TextOverflow::Clip,
                    )
                    .map(|s| s.width)
                    .unwrap_or(0.0)
            })
        };
        let Some(max_lines) = clamp_lines else {
            return self.content.clone();
        };
        let max_lines = max_lines.max(1);

        // Wrap once at max_width to discover line breaks.
        let full_span = runic::TextSpan::new(&self.content, style.clone());
        let lines = runic::with_shared_engine(|engine| {
            engine
                .shape_layout(
                    &[full_span],
                    Some(max_width),
                    runic::TextAlign::Start,
                    runic::TextOverflow::Clip,
                )
                .map(|s| s.lines)
                .unwrap_or_default()
        });
        let clipped = lines.len() > max_lines;
        let single_line_overflow = lines.first().is_some_and(|l| l.width > max_width);
        if !clipped && !single_line_overflow {
            return self.content.clone();
        }

        let prefix = if clipped {
            let last = match lines.get(max_lines - 1) {
                Some(l) => l,
                None => return self.content.clone(),
            };
            let mut cut = last.byte_offset + last.text.len();
            while cut > 0 && !self.content.is_char_boundary(cut) {
                cut -= 1;
            }
            &self.content[..cut.min(self.content.len())]
        } else {
            self.content.as_str()
        };

        let ellipsis = "…";
        let chars: Vec<char> = prefix.chars().collect();
        let mut lo = 0usize;
        let mut hi = chars.len();
        while lo < hi {
            let mid = (lo + hi).div_ceil(2);
            let candidate: String = chars[..mid].iter().collect::<String>() + ellipsis;
            if measure(&candidate) <= max_width {
                lo = mid;
            } else {
                hi = mid - 1;
            }
        }
        let mut out: String = chars[..lo].iter().collect();
        out.push_str(ellipsis);
        out
    }

    /// Measure the text for a concrete width proposal using the real shaper.
    fn measure_for_width(&self, max_width: Option<f32>) -> (f32, f32) {
        let style = self.runic_style();
        let display = self.display_text(max_width);
        let span = runic::TextSpan::new(&display, style);
        runic::with_shared_engine(|engine| {
            match engine.shape_layout(&[span], max_width, self.text_align, self.overflow_mode()) {
                Ok(shaped) => (shaped.width, shaped.height),
                Err(_) => (
                    self.content.chars().count() as f32 * self.font_size * 0.55,
                    self.font_size * self.line_height.unwrap_or(1.2),
                ),
            }
        })
    }
}

impl View for Text {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn companion_states(&self) -> Vec<Box<dyn cvkg_core::Companion>> {
        let mut bundle = self.companions.clone();
        if !self.content.is_empty() {
            bundle = bundle.with_label(self.content.clone());
        }
        bundle.to_vec()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        let world_id = {
            use std::hash::{Hash, Hasher};
            let mut s = std::collections::hash_map::DefaultHasher::new();
            "text".hash(&mut s);
            self.content.hash(&mut s);
            s.finish()
        };

        // Push a dedicated VNode so companions + 3D world-space attach to the Text
        // node itself rather than the parent.
        let vnode_name = if self.is_rtl() { "TextRTL" } else { "Text" };
        renderer.push_vnode_with_companions(rect, vnode_name, self.companions.to_vec());

        self.world.begin(renderer, world_id);

        let style = self.runic_style();
        let max_width = if self.wrap || self.truncate {
            Some(rect.width)
        } else {
            None
        };
        let display = self.display_text(max_width);
        let span = runic::TextSpan::new(&display, style);
        if let Some(shaped) =
            renderer.shape_rich_text(&[span], max_width, self.text_align, self.overflow_mode())
        {
            renderer.draw_shaped_text(&shaped, rect.x, rect.y);
        } else {
            renderer.draw_text_raw(&display, rect.x, rect.y, self.font_size, self.color);
        }

        if self.world.is_enabled() {
            renderer.end_world_space_panel(world_id);
        }

        renderer.pop_vnode();
    }

    fn intrinsic_size(&self, renderer: &mut dyn Renderer, proposal: SizeProposal) -> Size {
        let max_width = if self.wrap || self.truncate {
            proposal.width
        } else {
            None
        };
        let style = self.runic_style();
        let display = self.display_text(max_width);
        let span = runic::TextSpan::new(&display, style);
        if let Some(shaped) =
            renderer.shape_rich_text(&[span], max_width, self.text_align, self.overflow_mode())
        {
            Size {
                width: shaped.width / renderer.text_scale_factor(),
                height: shaped.height / renderer.text_scale_factor(),
            }
        } else {
            let (w, h) = self.measure_for_width(max_width);
            Size {
                width: w,
                height: h,
            }
        }
    }

    fn layout(&self) -> Option<&dyn LayoutView> {
        Some(self)
    }
}

impl LayoutView for Text {
    fn size_that_fits(
        &self,
        proposal: SizeProposal,
        _subviews: &[&dyn LayoutView],
        _cache: &mut LayoutCache,
    ) -> Size {
        let max_width = if self.wrap || self.truncate {
            proposal.width
        } else {
            None
        };
        let (w, h) = self.measure_for_width(max_width);
        Size {
            width: w,
            height: h,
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

/// Divider for separating content
#[derive(Clone)]
pub struct Divider {
    pub(crate) orientation: Orientation,
    pub(crate) width: f32,
    pub(crate) color: [f32; 4],
}

impl Divider {
    /// Create a horizontal divider. Default color is theme::border() (adaptive).
    pub fn horizontal() -> Self {
        Self {
            orientation: Orientation::Horizontal,
            width: 1.0,
            color: theme::border(),
        }
    }

    /// Create a vertical divider. Default color is theme::border() (adaptive).
    pub fn vertical() -> Self {
        Self {
            orientation: Orientation::Vertical,
            width: 1.0,
            color: theme::border(),
        }
    }
}

impl View for Divider {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        let (line_rect, color) = match self.orientation {
            Orientation::Horizontal => (
                Rect {
                    x: rect.x,
                    y: rect.y + (rect.height - self.width) / 2.0,
                    width: rect.width,
                    height: self.width,
                },
                self.color,
            ),
            Orientation::Vertical => (
                Rect {
                    x: rect.x + (rect.width - self.width) / 2.0,
                    y: rect.y,
                    width: self.width,
                    height: rect.height,
                },
                self.color,
            ),
        };
        renderer.fill_rect(line_rect, color);
    }

    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, proposal: SizeProposal) -> Size {
        match self.orientation {
            Orientation::Horizontal => Size {
                width: proposal.width.unwrap_or(0.0),
                height: self.width,
            },
            Orientation::Vertical => Size {
                width: self.width,
                height: proposal.height.unwrap_or(0.0),
            },
        }
    }
}

/// Spacer for flexible layout gaps
#[derive(Clone)]
pub struct Spacer {
    pub(crate) min_length: f32,
}

impl Spacer {
    pub fn new(min_length: f32) -> Self {
        Self { min_length }
    }
}

impl View for Spacer {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn layout(&self) -> Option<&dyn LayoutView> {
        Some(self)
    }

    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, proposal: SizeProposal) -> Size {
        Size {
            width: proposal.width.unwrap_or(self.min_length),
            height: proposal.height.unwrap_or(self.min_length),
        }
    }

    fn flex_weight(&self) -> f32 {
        1.0
    }
}

impl LayoutView for Spacer {
    fn size_that_fits(
        &self,
        proposal: SizeProposal,
        _subviews: &[&dyn LayoutView],
        _cache: &mut LayoutCache,
    ) -> Size {
        Size {
            width: proposal.width.unwrap_or(self.min_length),
            height: proposal.height.unwrap_or(self.min_length),
        }
    }

    fn place_subviews(
        &self,
        _bounds: Rect,
        _subviews: &mut [&mut dyn LayoutView],
        _cache: &mut LayoutCache,
    ) {
    }

    fn flex_weight(&self) -> f32 {
        1.0
    }
}

/// Canvas for custom drawing
#[derive(Clone)]
pub struct Canvas<F>
where
    F: Fn(&mut dyn Renderer, Rect) + Send + Sync + Clone + 'static,
{
    pub(crate) draw_func: F,
}

impl<F> Canvas<F>
where
    F: Fn(&mut dyn Renderer, Rect) + Send + Sync + Clone + 'static,
{
    pub fn new(draw_func: F) -> Self {
        Self { draw_func }
    }
}

impl<F> View for Canvas<F>
where
    F: Fn(&mut dyn Renderer, Rect) + Send + Sync + Clone + 'static,
{
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        (self.draw_func)(renderer, rect);
    }
}

/// Shape types for drawing primitives
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ShapeType {
    Rectangle,
    Circle,
    RoundedRectangle { corner_radius: f32 },
}

/// A standard vector Shape
#[derive(Clone)]
pub struct Shape {
    pub(crate) shape_type: ShapeType,
    pub(crate) fill: [f32; 4],
}

impl Shape {
    /// Create a rounded rect shape. Default fill is theme::surface_elevated() (adaptive).
    pub fn rounded_rect(corner_radius: f32) -> Self {
        Self {
            shape_type: ShapeType::RoundedRectangle { corner_radius },
            fill: theme::surface_elevated(),
        }
    }

    pub fn fill(mut self, color: [f32; 4]) -> Self {
        self.fill = color;
        self
    }

    pub fn theme_fill(mut self, key: &str) -> Self {
        self.fill = theme::color(key);
        self
    }
}

impl View for Shape {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        match self.shape_type {
            ShapeType::Rectangle => renderer.fill_rect(rect, self.fill),
            ShapeType::RoundedRectangle { corner_radius } => {
                renderer.fill_rounded_rect(rect, corner_radius, self.fill);
            }
            ShapeType::Circle => {
                renderer.fill_ellipse(rect, self.fill);
            }
        }
    }
}

/// Badge component for displaying small status or category tags.
#[derive(Clone)]
pub struct Badge {
    pub(crate) text: String,
    pub(crate) variant: BadgeVariant,
    pub(crate) size: BadgeSize,
    pub(crate) on_click: Option<Arc<dyn Fn() + Send + Sync>>,
    pub(crate) dot_indicator: bool,
    pub(crate) count_only: bool,
}

impl Badge {
    /// Create a new Badge component with the given text.
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            variant: BadgeVariant::Default,
            size: BadgeSize::Md,
            on_click: None,
            dot_indicator: false,
            count_only: false,
        }
    }

    /// Set the visual variant of the badge.
    pub fn variant(mut self, variant: BadgeVariant) -> Self {
        self.variant = variant;
        self
    }

    /// Set the size of the badge.
    pub fn size(mut self, size: BadgeSize) -> Self {
        self.size = size;
        self
    }

    /// Set an optional click callback.
    pub fn on_click(mut self, callback: impl Fn() + Send + Sync + 'static) -> Self {
        self.on_click = Some(Arc::new(callback));
        self
    }

    /// Enable the dot-indicator style (small dot + text) for status indicators.
    pub fn dot_indicator(mut self, enabled: bool) -> Self {
        self.dot_indicator = enabled;
        self
    }

    /// Enable count-badge mode (number in a circle) for notification counts.
    pub fn count_only(mut self, enabled: bool) -> Self {
        self.count_only = enabled;
        self
    }
}

/// Visual variants for Badge, each mapping to distinct colors.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BadgeVariant {
    Default,
    Secondary,
    Destructive,
    Outline,
    Success,
    Warning,
    Info,
}

/// Size variants controlling badge height and padding.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BadgeSize {
    /// Small: 16px height
    Sm,
    /// Medium: 24px height
    Md,
    /// Large: 32px height
    Lg,
}

impl BadgeSize {
    /// Returns the badge height in logical pixels.
    pub fn height(self) -> f32 {
        match self {
            BadgeSize::Sm => 16.0,
            BadgeSize::Md => 24.0,
            BadgeSize::Lg => 32.0,
        }
    }

    /// Returns the horizontal padding.
    pub fn h_padding(self) -> f32 {
        match self {
            BadgeSize::Sm => SPACE_XS,
            BadgeSize::Md => SPACE_SM,
            BadgeSize::Lg => SPACE_SM * 1.5,
        }
    }

    /// Returns the font size for the badge text.
    pub fn font_size(self) -> f32 {
        match self {
            BadgeSize::Sm => FONT_XS,
            BadgeSize::Md => FONT_SM,
            BadgeSize::Lg => FONT_SM,
        }
    }
}

impl BadgeVariant {
    /// Returns the (background_color, text_color) as RGBA arrays for this variant.
    pub fn colors(self) -> ([f32; 4], [f32; 4]) {
        match self {
            BadgeVariant::Default => (theme::accent(), theme::text()),
            BadgeVariant::Secondary => (theme::border_strong(), theme::text()),
            BadgeVariant::Destructive => (theme::error_color(), theme::text()),
            BadgeVariant::Outline => (theme::button_ghost_bg(), theme::accent()),
            BadgeVariant::Success => (theme::success(), theme::text()),
            BadgeVariant::Warning => (theme::warning(), theme::text()),
            BadgeVariant::Info => (theme::info(), theme::text()),
        }
    }
}

impl View for Badge {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(
            rect,
            if self.on_click.is_some() {
                "BadgeButton"
            } else {
                "Badge"
            },
        );
        if self.on_click.is_some() {
            renderer.register_a11y("button", &self.text);
            let on_click = self.on_click.clone();
            renderer.register_handler(
                "pointerclick",
                std::sync::Arc::new(move |_| {
                    if let Some(cb) = &on_click {
                        cb();
                    }
                }),
            );
            let on_click_key = self.on_click.clone();
            renderer.register_handler(
                "keydown",
                std::sync::Arc::new(move |event| {
                    if matches!(event, cvkg_core::Event::KeyDown { ref key, .. } if key == "Enter" || key == " ")
                        && let Some(cb) = &on_click_key {
                            cb();
                        }
                }),
            );
        } else {
            renderer.register_a11y("text", &self.text);
        }
        let (bg, text_color) = self.variant.colors();
        let height = self.size.height();
        let radius = height / 2.0;
        let font_size = self.size.font_size();

        let mut style = runic::TextStyle::new(&runic::effective_default_family(), font_size);
        style.color = [
            (text_color[0] * 255.0) as u8,
            (text_color[1] * 255.0) as u8,
            (text_color[2] * 255.0) as u8,
            (text_color[3] * 255.0) as u8,
        ];
        let span = runic::TextSpan::new(&self.text, style);

        if self.count_only {
            let (tw, th) = if let Some(shaped) = renderer.shape_rich_text(
                std::slice::from_ref(&span),
                None,
                runic::TextAlign::Start,
                runic::TextOverflow::Clip,
            ) {
                let sf = renderer.text_scale_factor();
                (shaped.width / sf, shaped.height / sf)
            } else {
                renderer.measure_text(&self.text, font_size)
            };
            let diameter = height.max(tw + SPACE_SM);
            let cr = Rect {
                x: rect.x,
                y: rect.y,
                width: diameter,
                height: diameter,
            };
            renderer.fill_ellipse(cr, bg);

            if let Some(shaped) = renderer.shape_rich_text(
                &[span],
                None,
                runic::TextAlign::Start,
                runic::TextOverflow::Clip,
            ) {
                renderer.draw_shaped_text(
                    &shaped,
                    rect.x + (diameter - tw) / 2.0,
                    rect.y + (diameter - th) / 2.0,
                );
            } else {
                renderer.draw_text_raw(
                    &self.text,
                    rect.x + (diameter - tw) / 2.0,
                    rect.y + (diameter - th) / 2.0,
                    font_size,
                    text_color,
                );
            }
            renderer.pop_vnode();
            return;
        }

        if self.variant == BadgeVariant::Outline {
            renderer.stroke_rounded_rect(rect, radius, text_color, 1.0);
        } else {
            renderer.fill_rounded_rect(rect, radius, bg);
        }

        let shaped_opt = renderer.shape_rich_text(
            std::slice::from_ref(&span),
            None,
            runic::TextAlign::Start,
            runic::TextOverflow::Clip,
        );
        let (tw, th) = if let Some(ref shaped) = shaped_opt {
            let sf = renderer.text_scale_factor();
            (shaped.width / sf, shaped.height / sf)
        } else {
            renderer.measure_text(&self.text, font_size)
        };
        let text_y = rect.y + (height - th) / 2.0;

        if self.dot_indicator {
            let dot_size = 8.0;
            let dot_rect = Rect {
                x: rect.x + self.size.h_padding(),
                y: rect.y + (height - dot_size) / 2.0,
                width: dot_size,
                height: dot_size,
            };
            let dot_color = if self.variant == BadgeVariant::Outline {
                text_color
            } else {
                bg
            };
            renderer.fill_ellipse(dot_rect, dot_color);

            let text_x = rect.x + self.size.h_padding() + dot_size + SPACE_XS;
            if let Some(shaped) = shaped_opt {
                renderer.draw_shaped_text(&shaped, text_x, text_y);
            } else {
                renderer.draw_text_raw(&self.text, text_x, text_y, font_size, text_color);
            }
        } else {
            // Center the shaped line box, whose baseline already carries the
            // font's half-leading (same contract as Text in HStacks).
            if let Some(shaped) = shaped_opt {
                renderer.draw_shaped_text(&shaped, rect.x + (rect.width - tw) / 2.0, text_y);
            } else {
                renderer.draw_text_raw(
                    &self.text,
                    rect.x + (rect.width - tw) / 2.0,
                    text_y,
                    font_size,
                    text_color,
                );
            }
        }
        renderer.pop_vnode();
    }

    fn intrinsic_size(&self, renderer: &mut dyn Renderer, _proposal: SizeProposal) -> Size {
        let height = self.size.height();
        let font_size = self.size.font_size();
        let h_pad = self.size.h_padding();

        let style = runic::TextStyle::new(&runic::effective_default_family(), font_size);
        let span = runic::TextSpan::new(&self.text, style);
        let tw = if let Some(shaped) = renderer.shape_rich_text(
            &[span],
            None,
            runic::TextAlign::Start,
            runic::TextOverflow::Clip,
        ) {
            shaped.width / renderer.text_scale_factor()
        } else {
            renderer.measure_text(&self.text, font_size).0
        };

        if self.count_only {
            let diameter = height.max(tw + SPACE_SM);
            return Size {
                width: diameter,
                height: diameter,
            };
        }

        let mut width = tw + h_pad * 2.0;
        if self.dot_indicator {
            width += 8.0 + SPACE_XS; // dot + gap
        }

        Size { width, height }
    }

    fn layout(&self) -> Option<&dyn LayoutView> {
        Some(self)
    }
}

impl LayoutView for Badge {
    fn size_that_fits(
        &self,
        _proposal: SizeProposal,
        _subviews: &[&dyn LayoutView],
        _cache: &mut LayoutCache,
    ) -> Size {
        let height = self.size.height();
        let font_size = self.size.font_size();
        let h_pad = self.size.h_padding();
        let tw = self.text.len() as f32 * font_size * 0.55;

        if self.count_only {
            let diameter = height.max(tw + SPACE_SM);
            return Size {
                width: diameter,
                height: diameter,
            };
        }

        let mut width = tw + h_pad * 2.0;
        if self.dot_indicator {
            width += 8.0 + SPACE_XS;
        }

        Size { width, height }
    }

    fn place_subviews(
        &self,
        _bounds: Rect,
        _subviews: &mut [&mut dyn LayoutView],
        _cache: &mut LayoutCache,
    ) {
    }
}

/// Skeleton component for displaying loading placeholders.
#[derive(Clone)]
pub struct Skeleton {
    pub(crate) width: Option<f32>,
    pub(crate) height: Option<f32>,
    pub(crate) rounded: bool,
}

impl Skeleton {
    pub fn new() -> Self {
        Self {
            width: None,
            height: None,
            rounded: true,
        }
    }

    pub fn size(mut self, width: f32, height: f32) -> Self {
        self.width = Some(width);
        self.height = Some(height);
        self
    }

    pub fn rounded(mut self, rounded: bool) -> Self {
        self.rounded = rounded;
        self
    }
}

impl Default for Skeleton {
    fn default() -> Self {
        Self::new()
    }
}

impl View for Skeleton {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        // Shimmer effect simulation using theme tokens
        let time = renderer.elapsed_time();
        let shimmer = (time * 2.0).sin() * 0.1;
        let base = theme::skeleton_base();
        let highlight = theme::skeleton_highlight();
        let color = [
            base[0] + shimmer + (highlight[0] - base[0]) * 0.5,
            base[1] + shimmer + (highlight[1] - base[1]) * 0.5,
            base[2] + shimmer + (highlight[2] - base[2]) * 0.5,
            1.0,
        ];

        if self.rounded {
            renderer.fill_rounded_rect(rect, 4.0, color);
        } else {
            renderer.fill_rect(rect, color);
        }
    }

    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, proposal: SizeProposal) -> Size {
        Size {
            width: self.width.or(proposal.width).unwrap_or(100.0),
            height: self.height.or(proposal.height).unwrap_or(20.0),
        }
    }
}

#[cfg(test)]
mod line_clamp_tests {
    use super::*;

    #[test]
    fn line_clamp_appends_ellipsis_when_wrapped_text_overflows() {
        let text =
            Text::new("alpha beta gamma delta epsilon zeta eta theta iota kappa").line_clamp(2);
        let display = text.display_text(Some(120.0));
        assert!(display.ends_with('…'), "expected ellipsis: {display}");
        let lines = runic::with_shared_engine(|engine| {
            let span = runic::TextSpan::new(&display, text.runic_style());
            engine
                .shape_layout(
                    &[span],
                    Some(120.0),
                    runic::TextAlign::Start,
                    runic::TextOverflow::Clip,
                )
                .map(|s| s.lines.len())
                .unwrap_or(0)
        });
        assert!(lines <= 2, "expected at most 2 lines, got {lines}");
    }

    #[test]
    fn line_clamp_leaves_short_text_untouched() {
        let text = Text::new("short").line_clamp(2);
        assert_eq!(text.display_text(Some(400.0)), "short");
    }
}
