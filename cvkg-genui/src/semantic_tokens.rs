//! Semantic design tokens for CVKG GenUI / app composition.
//!
//! Provides named color/typography roles so mockups and generated UIs can
//! reference stable semantic names (e.g. `gold-2`, `line-strong`, `on-gold`)
//! instead of ad-hoc hex literals. This keeps status/icon/label pairing
//! consistent across components.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// RGBA color in 0..=1 range.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct RgbaToken {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl RgbaToken {
    pub const fn new(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self { r, g, b, a }
    }

    /// Converts to a CSS-like hex string (`#RRGGBB` or `#RRGGBBAA`).
    pub fn to_hex(&self) -> String {
        let r = (self.r.clamp(0.0, 1.0) * 255.0).round() as u8;
        let g = (self.g.clamp(0.0, 1.0) * 255.0).round() as u8;
        let b = (self.b.clamp(0.0, 1.0) * 255.0).round() as u8;
        let a = (self.a.clamp(0.0, 1.0) * 255.0).round() as u8;
        if a == 255 {
            format!("#{r:02x}{g:02x}{b:02x}")
        } else {
            format!("#{r:02x}{g:02x}{b:02x}{a:02x}")
        }
    }

    /// Parses `#RGB`, `#RRGGBB`, or `#RRGGBBAA`.
    pub fn from_hex(hex: &str) -> Option<Self> {
        let h = hex.trim().strip_prefix('#')?;
        let (r, g, b, a) = match h.len() {
            3 => {
                let r = u8::from_str_radix(&h[0..1].repeat(2), 16).ok()?;
                let g = u8::from_str_radix(&h[1..2].repeat(2), 16).ok()?;
                let b = u8::from_str_radix(&h[2..3].repeat(2), 16).ok()?;
                (r, g, b, 255)
            }
            6 => (
                u8::from_str_radix(&h[0..2], 16).ok()?,
                u8::from_str_radix(&h[2..4], 16).ok()?,
                u8::from_str_radix(&h[4..6], 16).ok()?,
                255,
            ),
            8 => (
                u8::from_str_radix(&h[0..2], 16).ok()?,
                u8::from_str_radix(&h[2..4], 16).ok()?,
                u8::from_str_radix(&h[4..6], 16).ok()?,
                u8::from_str_radix(&h[6..8], 16).ok()?,
            ),
            _ => return None,
        };
        Some(Self::new(
            r as f32 / 255.0,
            g as f32 / 255.0,
            b as f32 / 255.0,
            a as f32 / 255.0,
        ))
    }

    pub fn to_array(self) -> [f32; 4] {
        [self.r, self.g, self.b, self.a]
    }
}

/// Typography role token.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TypographyRole {
    pub family: String,
    pub size_px: f32,
    pub weight: u16,
    pub line_height: f32,
    pub letter_spacing: f32,
}

impl TypographyRole {
    pub fn new(family: impl Into<String>, size_px: f32, weight: u16, line_height: f32) -> Self {
        Self {
            family: family.into(),
            size_px,
            weight,
            line_height,
            letter_spacing: 0.0,
        }
    }
}

/// Semantic color/status token map for app composition.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SemanticTokens {
    pub colors: BTreeMap<String, RgbaToken>,
    pub typography: BTreeMap<String, TypographyRole>,
}

impl Default for SemanticTokens {
    fn default() -> Self {
        Self::ruck_defaults()
    }
}

impl SemanticTokens {
    pub fn new() -> Self {
        Self {
            colors: BTreeMap::new(),
            typography: BTreeMap::new(),
        }
    }

    /// Default token set matching the Ruck mockup feedback.
    pub fn ruck_defaults() -> Self {
        let mut t = Self::new();
        // Gold
        t.colors
            .insert("gold".into(), RgbaToken::from_hex("#c9a24d").unwrap());
        t.colors
            .insert("gold-2".into(), RgbaToken::from_hex("#e2c36f").unwrap());
        t.colors
            .insert("on-gold".into(), RgbaToken::from_hex("#1a1408").unwrap());
        // Neutrals / lines
        t.colors
            .insert("bg".into(), RgbaToken::from_hex("#0e0f12").unwrap());
        t.colors
            .insert("surface".into(), RgbaToken::from_hex("#17191d").unwrap());
        t.colors
            .insert("line".into(), RgbaToken::from_hex("#2a2d33").unwrap());
        t.colors.insert(
            "line-strong".into(),
            RgbaToken::from_hex("#4a4f59").unwrap(),
        );
        t.colors
            .insert("text".into(), RgbaToken::from_hex("#f3f1ea").unwrap());
        t.colors
            .insert("text-muted".into(), RgbaToken::from_hex("#a7a39a").unwrap());
        // Status pairs (bg + line + fg)
        t.colors
            .insert("green-bg".into(), RgbaToken::from_hex("#132418").unwrap());
        t.colors
            .insert("green-line".into(), RgbaToken::from_hex("#2f7a4a").unwrap());
        t.colors
            .insert("green".into(), RgbaToken::from_hex("#7bd39a").unwrap());
        t.colors
            .insert("red-bg".into(), RgbaToken::from_hex("#2a1414").unwrap());
        t.colors
            .insert("red-line".into(), RgbaToken::from_hex("#8a3a3a").unwrap());
        t.colors
            .insert("red".into(), RgbaToken::from_hex("#f08a8a").unwrap());
        t.colors
            .insert("blue-bg".into(), RgbaToken::from_hex("#132033").unwrap());
        t.colors
            .insert("blue-line".into(), RgbaToken::from_hex("#3d6ea8").unwrap());
        t.colors
            .insert("blue".into(), RgbaToken::from_hex("#8cb8ff").unwrap());

        // Typography roles
        t.typography.insert(
            "display".into(),
            TypographyRole::new("Inter", 32.0, 700, 1.2),
        );
        t.typography
            .insert("title".into(), TypographyRole::new("Inter", 20.0, 600, 1.3));
        t.typography
            .insert("body".into(), TypographyRole::new("Inter", 14.0, 400, 1.5));
        t.typography
            .insert("label".into(), TypographyRole::new("Inter", 12.0, 600, 1.4));
        t.typography.insert(
            "mono".into(),
            TypographyRole::new("JetBrains Mono", 13.0, 400, 1.5),
        );
        t
    }

    pub fn color(&self, name: &str) -> Option<RgbaToken> {
        self.colors.get(name).copied()
    }

    pub fn typography_role(&self, name: &str) -> Option<&TypographyRole> {
        self.typography.get(name)
    }

    /// Insert or replace a color token.
    pub fn set_color(&mut self, name: impl Into<String>, color: RgbaToken) {
        self.colors.insert(name.into(), color);
    }

    /// Insert or replace a typography role.
    pub fn set_typography(&mut self, name: impl Into<String>, role: TypographyRole) {
        self.typography.insert(name.into(), role);
    }

    /// Resolve a token name to an `[r,g,b,a]` array, useful for render props.
    pub fn color_array(&self, name: &str) -> Option<[f32; 4]> {
        self.color(name).map(RgbaToken::to_array)
    }
}

impl SemanticTokens {
    /// Resolve a CSS-variable-style expression (`var(--gold-2)`) or bare token name.
    pub fn resolve_var(&self, expr: &str) -> Option<[f32; 4]> {
        let name = expr
            .trim()
            .strip_prefix("var(")
            .and_then(|s| s.strip_suffix(')'))
            .map(str::trim)
            .unwrap_or(expr.trim());
        let name = name.strip_prefix("--").unwrap_or(name);
        self.color(name).map(RgbaToken::to_array)
    }

    /// Recursively replace token references in a GenUI `Value` tree with RGBA arrays.
    pub fn resolve_value(&self, value: &crate::value::Value) -> crate::value::Value {
        use crate::value::Value;
        match value {
            Value::String(s) => match self.resolve_var(s) {
                Some(c) => Value::Array(c.iter().map(|v| Value::Number(*v as f64)).collect()),
                None => value.clone(),
            },
            Value::Array(items) => {
                Value::Array(items.iter().map(|v| self.resolve_value(v)).collect())
            }
            Value::Object(entries) => Value::Object(
                entries
                    .iter()
                    .map(|(k, v)| (k.clone(), self.resolve_value(v)))
                    .collect(),
            ),
            Value::Element(element) => {
                let mut copy = element.as_ref().clone();
                self.apply_to_element(&mut copy);
                Value::Element(Box::new(copy))
            }
            _ => value.clone(),
        }
    }

    /// Resolve semantic token references in an element's props and nested elements.
    pub fn apply_to_element(&self, element: &mut crate::types::ElementNode) {
        for (_, value) in &mut element.props {
            *value = self.resolve_value(value);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ruck_defaults_contain_requested_tokens() {
        let t = SemanticTokens::ruck_defaults();
        for name in [
            "gold-2",
            "green-bg",
            "green-line",
            "red-bg",
            "red-line",
            "blue-bg",
            "blue-line",
            "line",
            "line-strong",
            "on-gold",
        ] {
            assert!(t.color(name).is_some(), "missing token {name}");
        }
        for role in ["display", "title", "body", "label", "mono"] {
            assert!(t.typography_role(role).is_some(), "missing role {role}");
        }
    }

    #[test]
    fn genui_props_resolve_css_var_tokens() {
        use crate::types::ElementNode;
        use crate::value::Value;
        let mut element = ElementNode {
            type_name: "Surface".into(),
            props: vec![
                ("fill".into(), Value::String("var(--green-bg)".into())),
                ("label".into(), Value::String("Ready".into())),
            ],
            statement_id: None,
            component_id: None,
            partial: false,
            has_dynamic_props: false,
        };
        SemanticTokens::ruck_defaults().apply_to_element(&mut element);
        let fill = element.prop("fill").expect("fill prop");
        assert!(matches!(fill, Value::Array(v) if v.len() == 4));
        assert_eq!(element.prop("label"), Some(&Value::String("Ready".into())));
    }

    #[test]
    fn rgba_hex_round_trip() {
        let c = RgbaToken::from_hex("#c9a24d").unwrap();
        assert_eq!(c.to_hex(), "#c9a24d");
        let a = RgbaToken::from_hex("#11223344").unwrap();
        assert_eq!(a.to_hex(), "#11223344");
    }
}
