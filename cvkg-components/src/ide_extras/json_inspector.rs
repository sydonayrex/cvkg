//! Flat JSON key/value inspector with deterministic flattening and match highlighting.
//!
//! [`flatten_json`] produces `(dotted_key_path, rendered_value)` pairs in
//! deterministic order (object keys sorted, array indices ascending). Empty
//! objects and arrays are represented by explicit `"{}"` and `"[]"` rows so
//! they remain visible. [`matches_query`] finds rows whose path or value
//! contains a literal case-insensitive query. Rendering is virtualized via
//! `compute_virtual_list_window`, so 200+ key payloads stay cheap. This is a
//! flat inspector rather than a collapsible tree.

use crate::ide_project_panel::truncate_text;
use crate::theme;
use cvkg_core::virtual_list::compute_virtual_list_window;
use cvkg_core::{AriaProperties, AriaRole, Never, Rect, Renderer, View};

/// Flatten `value` into deterministic `(key_path, rendered_value)` leaf rows.
///
/// Object keys are sorted lexicographically; arrays use `[index]` segments;
/// strings are quoted and other scalars use their JSON representation.
pub fn flatten_json(value: &serde_json::Value, prefix: &str) -> Vec<(String, String)> {
    let mut rows = Vec::new();
    collect(value, prefix, &mut rows);
    rows
}

fn collect(value: &serde_json::Value, prefix: &str, out: &mut Vec<(String, String)>) {
    match value {
        serde_json::Value::Object(map) => {
            if map.is_empty() {
                out.push((prefix.to_string(), "{}".into()));
                return;
            }
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort();
            for key in keys {
                let path = if prefix.is_empty() {
                    key.clone()
                } else {
                    format!("{prefix}.{key}")
                };
                collect(&map[key], &path, out);
            }
        }
        serde_json::Value::Array(items) => {
            if items.is_empty() {
                out.push((prefix.to_string(), "[]".into()));
                return;
            }
            for (i, item) in items.iter().enumerate() {
                collect(item, &format!("{prefix}[{i}]"), out);
            }
        }
        serde_json::Value::String(s) => out.push((prefix.to_string(), format!("\"{s}\""))),
        other => out.push((prefix.to_string(), other.to_string())),
    }
}

/// Return indices of rows containing `query` case-insensitively in path or value.
pub fn matches_query(rows: &[(String, String)], query: &str) -> Vec<usize> {
    let needle = query.to_lowercase();
    if needle.is_empty() {
        return Vec::new();
    }
    rows.iter()
        .enumerate()
        .filter(|(_, (path, val))| {
            path.to_lowercase().contains(&needle) || val.to_lowercase().contains(&needle)
        })
        .map(|(i, _)| i)
        .collect()
}

/// Display-only [`View`] with no event handlers; state is driven by its constructor or fields.
/// Virtualized, searchable flat JSON inspector.
#[derive(Debug, Clone)]
pub struct JsonInspector {
    /// JSON document to inspect.
    pub value: serde_json::Value,
    /// Uniform row height in logical pixels.
    pub row_height: f32,
    /// Case-insensitive literal match filter.
    pub query: String,
}

impl View for JsonInspector {
    type Body = Never;

    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn aria_properties(&self) -> Option<AriaProperties> {
        Some(AriaProperties::new(AriaRole::Table, "JSON inspector"))
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        let rows = flatten_json(&self.value, "");
        let matched = matches_query(&rows, &self.query);
        let row_h = self.row_height.max(16.0);
        let header_h = 24.0;
        let body = Rect::new(
            rect.x,
            rect.y + header_h,
            rect.width,
            (rect.height - header_h).max(0.0),
        );
        let text = theme::text();
        let muted = theme::text_muted();
        let accent = theme::accent();
        let key_w = (rect.width * 0.48).max(60.0);

        renderer.push_clip_rect(rect);
        renderer.fill_rect(
            Rect::new(rect.x, rect.y, rect.width, header_h),
            theme::surface_elevated(),
        );
        renderer.draw_text_raw("KEY", rect.x + 8.0, rect.y + 16.0, 10.0, muted);
        renderer.draw_text_raw("VALUE", rect.x + key_w + 8.0, rect.y + 16.0, 10.0, muted);
        renderer.draw_line(
            rect.x,
            rect.y + header_h - 1.0,
            rect.x + rect.width,
            rect.y + header_h - 1.0,
            theme::border_strong(),
            1.0,
        );

        let window = compute_virtual_list_window(rows.len(), row_h, 0.0, body.height, 2);
        let matched_set: std::collections::HashSet<usize> = matched.into_iter().collect();
        for row in window.first_visible..window.last_visible {
            let (path, val) = &rows[row];
            let y = body.y + row as f32 * row_h;
            let is_match = matched_set.contains(&row);
            if is_match {
                renderer.fill_rect(
                    Rect::new(body.x, y, body.width, row_h),
                    theme::with_alpha(accent, 0.14),
                );
            }
            renderer.draw_line(
                body.x,
                y + row_h - 1.0,
                body.x + body.width,
                y + row_h - 1.0,
                theme::border(),
                1.0,
            );
            let max_key = ((key_w - 16.0) / 6.8).max(1.0) as usize;
            let max_val = ((body.width - key_w - 16.0) / 6.8).max(1.0) as usize;
            let key_color = if is_match { accent } else { text };
            renderer.draw_text_raw(
                &truncate_text(path, max_key),
                body.x + 8.0,
                y + 15.0,
                11.0,
                key_color,
            );
            renderer.draw_text_raw(
                &truncate_text(val, max_val),
                body.x + key_w + 8.0,
                y + 15.0,
                11.0,
                text,
            );
        }
        renderer.pop_clip_rect();
    }
}
