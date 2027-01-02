//! # CVKG Icon System
//!
//! Provides an icon registry and `Icon` component for rendering named icons.
//! Icons are defined as SVG path data and rendered via the GPU path rasterizer
//! (draw_svg) with material_id=0 (Opaque) and draw_order=200 (above UI chrome,
//! below overlays).
//!
//! ## Usage
//!
//! ```no_run
//! use cvkg_icons::{IconRegistry, IconData};
//!
//! let mut registry = IconRegistry::with_defaults();
//! registry.register("close", IconData::Svg("M6 6 L18 18 M18 6 L6 18".into()));
//! ```

use cvkg_core::layout::{LayoutCache, LayoutView, SizeProposal};
use cvkg_core::{AriaProperties, AriaRole, Never, Rect, Renderer, Size, View};
use std::collections::HashMap;

// --- Icon Data ---

/// Source data for an icon.
#[derive(Debug, Clone)]
pub enum IconData {
    /// SVG path data (SVG path `d` attribute format).
    Svg(String),
    /// Icon font glyph index (for future icon font support).
    Glyph(u32),
}

// --- Icon Registry ---

/// Thread-safe icon registry mapping icon names to their data.
///
/// Icons are registered by name and looked up at render time.
/// The registry ships with a default set of 24 common icons.
#[derive(Debug, Clone)]
pub struct IconRegistry {
    icons: HashMap<String, IconData>,
}

impl Default for IconRegistry {
    fn default() -> Self {
        Self::with_defaults()
    }
}

impl IconRegistry {
    /// Creates an empty icon registry.
    pub fn new() -> Self {
        Self {
            icons: HashMap::new(),
        }
    }

    /// Creates a registry pre-populated with the default icon set.
    pub fn with_defaults() -> Self {
        let mut reg = Self::new();
        reg.load_defaults();
        reg
    }

    /// Registers an icon by name, replacing any previous entry.
    pub fn register(&mut self, name: &str, data: IconData) {
        self.icons.insert(name.to_string(), data);
    }

    /// Returns the icon data for a name, or None if not found.
    pub fn get(&self, name: &str) -> Option<&IconData> {
        self.icons.get(name)
    }

    /// Returns true if the registry contains the given icon name.
    pub fn contains(&self, name: &str) -> bool {
        self.icons.contains_key(name)
    }

    /// Returns the number of registered icons.
    pub fn len(&self) -> usize {
        self.icons.len()
    }

    /// Returns true if the registry has no icons.
    pub fn is_empty(&self) -> bool {
        self.icons.is_empty()
    }

    fn load_defaults(&mut self) {
        // Navigation
        self.register("close", IconData::Svg("M6 6 L18 18 M18 6 L6 18".into()));
        self.register(
            "menu",
            IconData::Svg("M3 6 L21 6 M3 12 L21 12 M3 18 L21 18".into()),
        );
        self.register("chevron-right", IconData::Svg("M9 6 L15 12 L9 18".into()));
        self.register("chevron-down", IconData::Svg("M6 9 L12 15 L18 9".into()));
        self.register("chevron-left", IconData::Svg("M15 6 L9 12 L15 18".into()));
        self.register("chevron-up", IconData::Svg("M6 15 L12 9 L18 15".into()));
        self.register(
            "arrow-right",
            IconData::Svg("M5 12 L19 12 M13 6 L19 12 L13 18".into()),
        );
        self.register(
            "arrow-left",
            IconData::Svg("M19 12 L5 12 M11 6 L5 12 L11 18".into()),
        );

        // Actions
        self.register("add", IconData::Svg("M12 5 L12 19 M5 12 L19 12".into()));
        self.register("remove", IconData::Svg("M5 12 L19 12".into()));
        self.register(
            "search",
            IconData::Svg("M11 4 A7 7 0 1 0 11 18 A7 7 0 1 0 11 4 M16 16 L21 21".into()),
        );
        self.register("settings", IconData::Svg("M12 8 A4 4 0 1 0 12 16 A4 4 0 1 0 12 8 M12 1 L12 4 M12 20 L12 23 M1 12 L4 12 M20 12 L23 12".into()));
        self.register(
            "edit",
            IconData::Svg("M3 21 L3 17 L17 7 L21 11 L7 21 Z".into()),
        );
        self.register("delete", IconData::Svg("M6 6 L18 18 M18 6 L6 18".into()));
        self.register(
            "copy",
            IconData::Svg("M8 4 L8 16 L20 16 L20 8 L16 4 Z M8 8 L16 8 L16 4".into()),
        );
        self.register("check", IconData::Svg("M4 12 L10 18 L20 6".into()));

        // Status
        self.register(
            "info",
            IconData::Svg(
                "M12 4 A8 8 0 1 0 12 20 A8 8 0 1 0 12 4 M12 11 L12 17 M12 8 L12 8.5".into(),
            ),
        );
        self.register(
            "warning",
            IconData::Svg("M12 3 L22 21 L2 21 Z M12 10 L12 15 M12 17 L12 17.5".into()),
        );
        self.register(
            "error",
            IconData::Svg(
                "M12 4 A8 8 0 1 0 12 20 A8 8 0 1 0 12 4 M12 8 L12 13 M12 16 L12 16.5".into(),
            ),
        );
        self.register(
            "success",
            IconData::Svg("M12 4 A8 8 0 1 0 12 20 A8 8 0 1 0 12 4 M8 12 L11 15 L16 9".into()),
        );

        // Media
        self.register("play", IconData::Svg("M8 5 L19 12 L8 19 Z".into()));
        self.register("pause", IconData::Svg("M6 5 L6 19 M18 5 L18 19".into()));
        self.register("stop", IconData::Svg("M5 5 L19 5 L19 19 L5 19 Z".into()));

        // Misc
        self.register(
            "home",
            IconData::Svg("M3 12 L12 3 L21 12 L21 21 L3 21 Z".into()),
        );
        self.register(
            "user",
            IconData::Svg("M12 4 A4 4 0 1 0 12 12 A4 4 0 1 0 12 4 M4 21 A8 8 0 1 1 20 21".into()),
        );
        self.register(
            "calendar",
            IconData::Svg("M4 4 L20 4 L20 20 L4 20 Z M4 10 L20 10 M8 4 L8 2 M16 4 L16 2".into()),
        );
        self.register(
            "mail",
            IconData::Svg("M3 5 L21 5 L21 19 L3 19 Z M3 5 L12 13 L21 5".into()),
        );

        // App-shell / productivity icons (24x24 stroke grid)
        self.register(
            "folder",
            IconData::Svg("M3 7 L3 19 L21 19 L21 8 L12 8 L10 5 L3 5 Z".into()),
        );
        self.register(
            "book",
            IconData::Svg("M4 5 L4 19 M4 5 L11 5 L11 19 M20 5 L20 19 M20 5 L13 5 L13 19".into()),
        );
        self.register(
            "compass",
            IconData::Svg(
                "M12 3 A9 9 0 1 0 12 21 A9 9 0 1 0 12 3 M15 9 L13 13 L9 15 L11 11 Z".into(),
            ),
        );
        self.register(
            "puzzle",
            IconData::Svg(
                "M4 9 L8 9 L8 5 L12 5 L12 8 L16 8 L16 12 L20 12 L20 16 L16 16 L16 20 L8 20 L8 16 L4 16 Z".into(),
            ),
        );
        self.register(
            "sparkles",
            IconData::Svg(
                "M12 3 L14 9 L20 11 L14 13 L12 19 L10 13 L4 11 L10 9 Z M19 4 L19 8 M17 6 L21 6"
                    .into(),
            ),
        );
        self.register(
            "paperclip",
            IconData::Svg("M8 12 L15 5 A3 3 0 0 1 19 9 L10 18 A5 5 0 0 1 3 11 L12 3".into()),
        );
        self.register(
            "mic",
            IconData::Svg("M9 5 A3 3 0 0 1 15 5 L15 11 A3 3 0 0 1 9 11 Z M5 11 A7 7 0 0 0 19 11 M12 18 L12 21".into()),
        );
        self.register(
            "send",
            IconData::Svg("M12 19 L12 5 M6 11 L12 5 L18 11".into()),
        );
        self.register(
            "pin",
            IconData::Svg("M9 4 L15 4 L14 10 L17 13 L7 13 L10 10 Z M12 13 L12 21".into()),
        );
        self.register(
            "clock",
            IconData::Svg("M12 4 A8 8 0 1 0 12 20 A8 8 0 1 0 12 4 M12 8 L12 12 L15 14".into()),
        );
        self.register(
            "more",
            IconData::Svg("M5 12 L5.2 12 M12 12 L12.2 12 M19 12 L19.2 12".into()),
        );
        self.register(
            "sidebar",
            IconData::Svg("M3 5 L21 5 L21 19 L3 19 Z M9 5 L9 19".into()),
        );
        self.register(
            "panel-right",
            IconData::Svg("M3 5 L21 5 L21 19 L3 19 Z M15 5 L15 19".into()),
        );
        self.register(
            "terminal",
            IconData::Svg("M4 7 L9 12 L4 17 M11 17 L20 17".into()),
        );
        self.register(
            "code",
            IconData::Svg("M9 7 L4 12 L9 17 M15 7 L20 12 L15 17".into()),
        );
        self.register(
            "globe",
            IconData::Svg("M12 3 A9 9 0 1 0 12 21 A9 9 0 1 0 12 3 M3 12 L21 12 M12 3 A12 12 0 0 1 12 21 A12 12 0 0 1 12 3".into()),
        );
        self.register(
            "layers",
            IconData::Svg(
                "M12 3 L21 8 L12 13 L3 8 Z M3 12 L12 17 L21 12 M3 16 L12 21 L21 16".into(),
            ),
        );
        self.register(
            "grid",
            IconData::Svg("M4 4 L10 4 L10 10 L4 10 Z M14 4 L20 4 L20 10 L14 10 Z M4 14 L10 14 L10 20 L4 20 Z M14 14 L20 14 L20 20 L14 20 Z".into()),
        );
        self.register(
            "list",
            IconData::Svg(
                "M8 6 L20 6 M8 12 L20 12 M8 18 L20 18 M4 6 L4.2 6 M4 12 L4.2 12 M4 18 L4.2 18"
                    .into(),
            ),
        );
        self.register(
            "inbox",
            IconData::Svg(
                "M4 12 L7 5 L17 5 L20 12 L20 19 L4 19 Z M4 12 L9 12 L10 15 L14 15 L15 12 L20 12"
                    .into(),
            ),
        );
        self.register(
            "bell",
            IconData::Svg(
                "M6 17 L18 17 L16 14 L16 10 A4 4 0 0 0 8 10 L8 14 Z M10 18 A2 2 0 0 0 14 18".into(),
            ),
        );
        self.register(
            "shield",
            IconData::Svg("M12 3 L20 6 L20 12 A8 8 0 0 1 12 21 A8 8 0 0 1 4 12 L4 6 Z".into()),
        );
        self.register(
            "refresh",
            IconData::Svg("M20 12 A8 8 0 1 1 16 5 M16 3 L16 6 L19 6".into()),
        );
        self.register(
            "file",
            IconData::Svg("M6 3 L14 3 L19 8 L19 21 L6 21 Z M14 3 L14 8 L19 8".into()),
        );
        self.register(
            "filter",
            IconData::Svg("M4 6 L20 6 L14 12 L14 19 L10 17 L10 12 Z".into()),
        );
        self.register(
            "chevrons",
            IconData::Svg("M7 9 L12 4 L17 9 M7 15 L12 20 L17 15".into()),
        );
        self.register(
            "external",
            IconData::Svg("M14 4 L20 4 L20 10 M20 4 L11 13 M8 6 L4 6 L4 20 L18 20 L18 16".into()),
        );
        self.register(
            "lock",
            IconData::Svg("M6 11 L18 11 L18 20 L6 20 Z M8 11 L8 8 A4 4 0 0 1 16 8 L16 11".into()),
        );
        self.register(
            "eye",
            IconData::Svg(
                "M3 12 A10 7 0 0 1 21 12 A10 7 0 0 1 3 12 M12 9 A3 3 0 1 0 12 15 A3 3 0 1 0 12 9"
                    .into(),
            ),
        );
        self.register(
            "warn",
            IconData::Svg("M12 4 L21 20 L3 20 Z M12 10 L12 14 M12 17 L12 17.4".into()),
        );
        self.register(
            "check-square",
            IconData::Svg("M4 4 L20 4 L20 20 L4 20 Z M8 12 L11 15 L16 9".into()),
        );
        self.register(
            "panel-left",
            IconData::Svg("M3 5 L21 5 L21 19 L3 19 Z M9 5 L9 19".into()),
        );
        self.register(
            "circle",
            IconData::Svg("M12 4 A8 8 0 1 0 12 20 A8 8 0 1 0 12 4".into()),
        );
        self.register(
            "dot",
            IconData::Svg("M10 12 A2 2 0 1 0 14 12 A2 2 0 1 0 10 12".into()),
        );
        self.register(
            "zap",
            IconData::Svg("M13 3 L4 14 L11 14 L10 21 L20 9 L13 9 Z".into()),
        );
        self.register(
            "wand",
            IconData::Svg("M4 20 L16 8 M14 4 L14 8 M14 4 L18 4 M18 10 L20 10 M11 4 L11 5".into()),
        );
        self.register(
            "graduation",
            IconData::Svg("M3 9 L12 5 L21 9 L12 13 Z M7 11 L7 16 A5 3 0 0 0 17 16 L17 11".into()),
        );
        self.register(
            "coffee",
            IconData::Svg("M5 9 L17 9 L17 16 A3 3 0 0 1 14 19 L8 19 A3 3 0 0 1 5 16 Z M17 11 L19 11 A2 2 0 0 1 19 15 L17 15".into()),
        );
        self.register(
            "cloud",
            IconData::Svg("M7 18 A4 4 0 0 1 7 10 A5 5 0 0 1 17 10 A4 4 0 0 1 17 18 Z".into()),
        );
        self.register(
            "heart",
            IconData::Svg("M12 20 C5 15 3 11 3 8 A4.5 4.5 0 0 1 12 6 A4.5 4.5 0 0 1 21 8 C21 11 19 15 12 20 Z".into()),
        );
        self.register(
            "chat",
            IconData::Svg("M4 5 L20 5 L20 16 L10 16 L6 20 L6 16 L4 16 Z".into()),
        );
        self.register(
            "chip",
            IconData::Svg("M7 7 L17 7 L17 17 L7 17 Z M10 10 L14 10 L14 14 L10 14 Z M12 3 L12 7 M12 17 L12 21 M3 12 L7 12 M17 12 L21 12".into()),
        );
        self.register(
            "kanban",
            IconData::Svg(
                "M4 4 L9 4 L9 20 L4 20 Z M10 4 L15 4 L15 14 L10 14 Z M16 4 L20 4 L20 17 L16 17 Z"
                    .into(),
            ),
        );
        self.register(
            "snowflake",
            IconData::Svg("M12 3 L12 21 M4 7.5 L20 16.5 M4 16.5 L20 7.5 M9.5 5 L12 7.5 L14.5 5 M9.5 19 L12 16.5 L14.5 19".into()),
        );
        self.register(
            "monitor",
            IconData::Svg("M3 5 L21 5 L21 17 L3 17 Z M8 21 L16 21 M12 17 L12 21".into()),
        );
        self.register(
            "bot",
            IconData::Svg(
                "M5 9 L19 9 L19 19 L5 19 Z M12 4 L12 9 M9 13 L9.3 13 M15 13 L15.3 13 M9 16 L15 16"
                    .into(),
            ),
        );
        self.register(
            "plug",
            IconData::Svg(
                "M9 3 L9 8 M15 3 L15 8 M6 8 L18 8 L18 12 A6 6 0 0 1 6 12 Z M12 18 L12 21".into(),
            ),
        );
    }
}

// --- Icon Component ---

/// A view that renders a named icon from a registry.
///
/// The icon is drawn as an SVG path centered within the given rect.
/// If the icon name is not found in the registry, nothing is rendered.
///
/// # Accessibility
///
/// Always provide an `aria_label` for screen readers. Decorative icons
/// should use `aria_hidden: true`.
#[derive(Clone)]
pub struct Icon<'a> {
    registry: &'a IconRegistry,
    name: &'a str,
    color: [f32; 4],
    size: f32,
    aria_label: Option<&'a str>,
    aria_hidden: bool,
}

impl<'a> Icon<'a> {
    /// Creates a new icon view referencing the given registry and icon name.
    pub fn new(registry: &'a IconRegistry, name: &'a str) -> Self {
        Self {
            registry,
            name,
            color: [1.0, 1.0, 1.0, 1.0],
            size: 20.0,
            aria_label: None,
            aria_hidden: false,
        }
    }

    /// Set the square layout size in logical pixels (default 20).
    pub fn size(mut self, size: f32) -> Self {
        self.size = size.max(0.0);
        self
    }

    /// Sets the icon color (RGBA, 0.0-1.0 range).
    pub fn with_color(mut self, color: [f32; 4]) -> Self {
        self.color = color;
        self
    }

    /// Sets the accessibility label for screen readers.
    pub fn with_aria_label(mut self, label: &'a str) -> Self {
        self.aria_label = Some(label);
        self
    }

    /// Marks this icon as decorative (hidden from screen readers).
    pub fn decorative(mut self) -> Self {
        self.aria_hidden = true;
        self
    }
}

impl<'a> View for Icon<'a> {
    type Body = Never;

    fn body(self) -> Self::Body {
        panic!("Icon is a leaf component")
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        let Some(data) = self.registry.get(self.name) else {
            return;
        };

        match data {
            IconData::Svg(path_data) => {
                // Build a minimal SVG string from the path data.
                // The SVG viewBox is 24x24 (standard icon grid).
                let r = (self.color[0].clamp(0.0, 1.0) * 255.0).round() as u8;
                let g = (self.color[1].clamp(0.0, 1.0) * 255.0).round() as u8;
                let b = (self.color[2].clamp(0.0, 1.0) * 255.0).round() as u8;
                let a = self.color[3].clamp(0.0, 1.0);
                let escaped_path = escape_xml_attr(path_data);
                let svg = format!(
                    r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="{}" height="{}"><path d="{}" fill="none" stroke="#{:02x}{:02x}{:02x}" stroke-opacity="{}" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/></svg>"##,
                    rect.width, rect.height, escaped_path, r, g, b, a,
                );
                renderer.draw_svg_with_offset(&svg, rect, 0.0);
            }
            IconData::Glyph(idx) => {
                // Render the icon font glyph by converting the glyph index
                // (which is a Unicode codepoint) to a character and drawing it
                // as text at the icon's position with the icon's color.
                if let Some(ch) = char::from_u32(*idx) {
                    let mut text_buf = [0u8; 4];
                    let text = ch.encode_utf8(&mut text_buf);
                    renderer.draw_text_raw(text, rect.x, rect.y, rect.height, self.color);
                }
            }
        }
    }

    fn aria_properties(&self) -> Option<AriaProperties> {
        if self.aria_hidden {
            return Some(AriaProperties::new(AriaRole::Presentation, ""));
        }
        self.aria_label
            .map(|label| AriaProperties::new(AriaRole::Img, label))
    }

    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, _proposal: SizeProposal) -> Size {
        Size {
            width: self.size,
            height: self.size,
        }
    }

    fn layout(&self) -> Option<&dyn LayoutView> {
        Some(self)
    }
}

impl LayoutView for Icon<'_> {
    fn size_that_fits(
        &self,
        _proposal: SizeProposal,
        _subviews: &[&dyn LayoutView],
        _cache: &mut LayoutCache,
    ) -> Size {
        Size {
            width: self.size,
            height: self.size,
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

// --- Tests ---

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_default_has_icons() {
        let reg = IconRegistry::with_defaults();
        assert!(reg.len() >= 20, "default registry should have 20+ icons");
    }

    #[test]
    fn registry_contains_defaults() {
        let reg = IconRegistry::with_defaults();
        assert!(reg.contains("close"));
        assert!(reg.contains("menu"));
        assert!(reg.contains("add"));
        assert!(reg.contains("search"));
        assert!(reg.contains("settings"));
        assert!(reg.contains("check"));
        assert!(reg.contains("warning"));
        assert!(reg.contains("error"));
        assert!(reg.contains("home"));
        assert!(reg.contains("user"));
    }

    #[test]
    fn registry_register_and_get() {
        let mut reg = IconRegistry::new();
        assert!(reg.is_empty());
        reg.register("test", IconData::Svg("M0 0 L1 1".into()));
        assert_eq!(reg.len(), 1);
        assert!(reg.contains("test"));
        assert!(matches!(reg.get("test"), Some(IconData::Svg(_))));
    }

    #[test]
    fn registry_replace() {
        let mut reg = IconRegistry::new();
        reg.register("a", IconData::Svg("M0 0".into()));
        reg.register("a", IconData::Svg("M1 1".into()));
        assert_eq!(reg.len(), 1);
        assert_eq!(reg.get("a").unwrap().clone().svg_path(), Some("M1 1"));
    }

    #[test]
    fn icon_component_new() {
        let reg = IconRegistry::with_defaults();
        let icon = Icon::new(&reg, "close");
        assert_eq!(icon.name, "close");
        assert_eq!(icon.color, [1.0, 1.0, 1.0, 1.0]);
        assert!(!icon.aria_hidden);
    }

    #[test]
    fn icon_component_with_color() {
        let reg = IconRegistry::with_defaults();
        let icon = Icon::new(&reg, "close").with_color([0.5, 0.5, 0.5, 1.0]);
        assert_eq!(icon.color, [0.5, 0.5, 0.5, 1.0]);
    }

    #[test]
    fn icon_component_decorative() {
        let reg = IconRegistry::with_defaults();
        let icon = Icon::new(&reg, "close").decorative();
        assert!(icon.aria_hidden);
    }

    #[test]
    fn icon_component_with_aria_label() {
        let reg = IconRegistry::with_defaults();
        let icon = Icon::new(&reg, "close").with_aria_label("Close dialog");
        assert_eq!(icon.aria_label, Some("Close dialog"));
    }
}

#[cfg(test)]
mod smoke_tests {
    use super::*;

    #[test]
    fn icon_registry_default_constructs() {
        let reg = IconRegistry::default();
        assert!(!reg.is_empty());
        assert!(reg.len() >= 20);
    }

    #[test]
    fn icon_data_svg_constructs() {
        let data = IconData::Svg("M0 0 L1 1".into());
        assert_eq!(data.svg_path(), Some("M0 0 L1 1"));
    }

    #[test]
    fn icon_data_glyph_constructs() {
        let data = IconData::Glyph(65);
        assert_eq!(data.svg_path(), None);
    }

    #[test]
    fn escape_xml_attr_escapes_special_chars() {
        let malicious = r#"M0 0" onload="alert(1)" <script>&'</script>"#;
        let escaped = escape_xml_attr(malicious);
        assert!(!escaped.contains('"'));
        assert!(!escaped.contains('<'));
        assert!(!escaped.contains('>'));
        assert!(escaped.contains("&quot;"));
        assert!(escaped.contains("&lt;script&gt;"));
        assert!(escaped.contains("&amp;&apos;"));
    }
}

/// Escape XML attribute special characters so untrusted path strings
/// cannot break out of `<path d="...">`.
fn escape_xml_attr(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            _ => out.push(ch),
        }
    }
    out
}

impl IconData {
    /// Returns the SVG path string if this is an Svg variant.
    pub fn svg_path(&self) -> Option<&str> {
        match self {
            IconData::Svg(s) => Some(s),
            IconData::Glyph(_) => None,
        }
    }
}
