//! PromptForge -- Prompt Template Editor with variable binding UI.
//!
//! Provides a prompt template editor with {{variable}} placeholders and
//! a side panel for filling in variable values.

use crate::flexiscope::{ContainerLayout, ScopeThreshold};
use crate::theme;
use cvkg_core::{AriaProperties, AriaRole, Event, Never, Rect, Renderer, View};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// Responsive layout mode selected by the container width of [`PromptForge`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ForgeLayout {
    /// Narrow container: template only with an inline variable summary.
    #[default]
    Compact,
    /// Wide container: template plus variable-binding side panel.
    Wide,
}

impl ContainerLayout for ForgeLayout {}

/// Container-query breakpoints for [`PromptForge`].
pub const FORGE_BREAKPOINTS: &[ScopeThreshold<ForgeLayout>] = &[
    ScopeThreshold {
        min_width: 0.0,
        mode: ForgeLayout::Compact,
    },
    ScopeThreshold {
        min_width: 420.0,
        mode: ForgeLayout::Wide,
    },
];

/// Injectable palette for [`PromptForge`], derived from [`crate::theme`].
#[derive(Debug, Clone)]
pub struct ForgePalette {
    pub surface: [f32; 4],
    pub border: [f32; 4],
    pub text: [f32; 4],
    pub variable: [f32; 4],
    pub muted: [f32; 4],
}

impl Default for ForgePalette {
    fn default() -> Self {
        Self {
            surface: theme::surface_elevated(),
            border: theme::border_strong(),
            text: theme::text(),
            variable: theme::accent(),
            muted: theme::text_muted(),
        }
    }
}

impl ForgePalette {
    /// Override the panel surface color.
    pub fn with_surface(mut self, c: [f32; 4]) -> Self {
        self.surface = c;
        self
    }
    /// Override the border color.
    pub fn with_border(mut self, c: [f32; 4]) -> Self {
        self.border = c;
        self
    }
    /// Override the primary text color.
    pub fn with_text(mut self, c: [f32; 4]) -> Self {
        self.text = c;
        self
    }
    /// Override the variable highlight color.
    pub fn with_variable(mut self, c: [f32; 4]) -> Self {
        self.variable = c;
        self
    }
    /// Override the muted label color.
    pub fn with_muted(mut self, c: [f32; 4]) -> Self {
        self.muted = c;
        self
    }
}

/// A prompt template with {{variable}} placeholders.
///
/// # Syntax:
/// - `{{name}}` -- required variable (highlighted in accent color)
/// - `{{name:default}}` -- variable with default value (highlighted in muted color)
#[doc(alias = "PromptBuilder")]
#[derive(Clone)]
pub struct PromptForge {
    template: String,
    variables: Arc<Mutex<HashMap<String, String>>>,
    segments: Vec<ForgeSegment>,
    palette: Option<ForgePalette>,
    /// Name of the currently selected variable in the binding side panel.
    selected_var: Arc<Mutex<Option<String>>>,
    /// Enable container-query layout selection (default `true`).
    responsive: bool,
}

#[derive(Debug, Clone)]
pub enum ForgeSegment {
    Text(String),
    Variable {
        name: String,
        default: Option<String>,
    },
}

impl PromptForge {
    pub fn new(template: impl Into<String>) -> Self {
        let template = template.into();
        let segments = Self::parse(&template);
        Self {
            template,
            variables: Arc::new(Mutex::new(HashMap::new())),
            segments,
            palette: None,
            selected_var: Arc::new(Mutex::new(None)),
            responsive: true,
        }
    }

    /// Toggle container-query layout adaptation.
    pub fn responsive(mut self, responsive: bool) -> Self {
        self.responsive = responsive;
        self
    }

    /// Layout mode selected for a given container width.
    pub fn layout_for_width(&self, width: f32) -> ForgeLayout {
        if !self.responsive {
            return ForgeLayout::Wide;
        }
        ForgeLayout::select_mode(width, FORGE_BREAKPOINTS)
    }

    /// Override the palette used for template and variable-binding rows.
    pub fn palette(mut self, palette: ForgePalette) -> Self {
        self.palette = Some(palette);
        self
    }

    /// Unique variable names parsed from the template, in appearance order.
    pub fn variable_names(&self) -> Vec<String> {
        let mut names = Vec::new();
        for segment in &self.segments {
            if let ForgeSegment::Variable { name, .. } = segment
                && !names.contains(name)
            {
                names.push(name.clone());
            }
        }
        names
    }

    /// Set a variable value.
    pub fn set_variable(&self, name: &str, value: impl Into<String>) {
        if let Ok(mut vars) = self.variables.lock() {
            vars.insert(name.to_string(), value.into());
        }
    }

    /// Get a variable value.
    pub fn get_variable(&self, name: &str) -> Option<String> {
        self.variables
            .lock()
            .ok()
            .and_then(|v| v.get(name).cloned())
    }

    /// Get the rendered prompt with all variables substituted.
    pub fn rendered(&self) -> String {
        let vars = match self.variables.lock() {
            Ok(v) => v.clone(),
            Err(_) => return self.template.clone(),
        };

        let mut result = String::new();
        for segment in &self.segments {
            match segment {
                ForgeSegment::Text(t) => result.push_str(t),
                ForgeSegment::Variable { name, default } => {
                    if let Some(value) = vars.get(name) {
                        result.push_str(value);
                    } else if let Some(default) = default {
                        result.push_str(default);
                    } else {
                        result.push_str(&format!("{{{{{}}}}}", name));
                    }
                }
            }
        }
        result
    }

    /// Get the template string.
    pub fn template(&self) -> &str {
        &self.template
    }

    /// Get the parsed segments.
    pub fn segments(&self) -> &[ForgeSegment] {
        &self.segments
    }

    fn parse(template: &str) -> Vec<ForgeSegment> {
        let mut segments = Vec::new();
        let mut current_pos = 0;

        while current_pos < template.len() {
            if let Some(start) = template[current_pos..].find("{{") {
                let abs_start = current_pos + start;

                if abs_start > current_pos {
                    segments.push(ForgeSegment::Text(
                        template[current_pos..abs_start].to_string(),
                    ));
                }

                if let Some(end_offset) = template[abs_start + 2..].find("}}") {
                    let abs_end = abs_start + 2 + end_offset;
                    let var_content = &template[abs_start + 2..abs_end];

                    let (name, default) = if let Some(colon_pos) = var_content.find(':') {
                        (
                            var_content[..colon_pos].trim().to_string(),
                            Some(var_content[colon_pos + 1..].trim().to_string()),
                        )
                    } else {
                        (var_content.trim().to_string(), None)
                    };

                    if !name.is_empty() {
                        segments.push(ForgeSegment::Variable { name, default });
                    }

                    current_pos = abs_end + 2;
                } else {
                    segments.push(ForgeSegment::Text(template[current_pos..].to_string()));
                    break;
                }
            } else {
                segments.push(ForgeSegment::Text(template[current_pos..].to_string()));
                break;
            }
        }

        segments
    }
}

impl View for PromptForge {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "PromptForge");
        let p = self.palette.clone().unwrap_or_default();
        let panel_w = match self.layout_for_width(rect.width) {
            ForgeLayout::Compact => 0.0,
            ForgeLayout::Wide => (rect.width * 0.38).max(160.0).min(rect.width * 0.5),
        };
        let template_rect = Rect::new(rect.x, rect.y, rect.width - panel_w, rect.height);
        let panel_rect = Rect::new(rect.x + template_rect.width, rect.y, panel_w, rect.height);

        renderer.fill_rounded_rect(template_rect, 6.0, p.surface);
        renderer.stroke_rounded_rect(template_rect, 6.0, p.border, 1.0);
        renderer.fill_rounded_rect(panel_rect, 6.0, theme::surface());
        renderer.stroke_rounded_rect(panel_rect, 6.0, p.border, 1.0);
        renderer.draw_text_raw(
            "Variables",
            panel_rect.x + 10.0,
            panel_rect.y + 10.0,
            12.0,
            p.muted,
        );

        let mut x = template_rect.x + 10.0;
        let mut y = template_rect.y + 12.0;
        let line_height = 20.0;

        for segment in &self.segments {
            match segment {
                ForgeSegment::Text(text) => {
                    renderer.draw_text_raw(text, x, y, 14.0, p.text);
                    let (w, _) = renderer.measure_text(text, 14.0);
                    x += w;
                }
                ForgeSegment::Variable { name, default } => {
                    let display = if let Some(default) = default {
                        format!("{}:{}", name, default)
                    } else {
                        name.clone()
                    };
                    let var_text = format!("{{{{{}}}}}", display);
                    let color = if default.is_some() {
                        p.muted
                    } else {
                        p.variable
                    };
                    renderer.draw_text_raw(&var_text, x, y, 14.0, color);
                    let (w, _) = renderer.measure_text(&var_text, 14.0);
                    x += w;
                }
            }
            if x > template_rect.x + template_rect.width - 20.0 {
                x = template_rect.x + 10.0;
                y += line_height;
            }
        }

        // Variable-binding side panel: one row per unique variable.
        let names = self.variable_names();
        if panel_w == 0.0 {
            let summary = format!("{} variables (widen pane to bind)", names.len());
            renderer.draw_text_raw(
                &summary,
                template_rect.x + 10.0,
                template_rect.y + template_rect.height - 24.0,
                11.0,
                p.muted,
            );
        }
        let selected = self.selected_var.lock().ok().and_then(|s| s.clone());
        let row_h = 28.0;
        let vars = self.variables.clone();
        let selected_var = self.selected_var.clone();
        let names_for_handler = names.clone();
        let rows_rect = crate::to_world(renderer, panel_rect);
        renderer.register_handler(
            "pointerdown",
            Arc::new(move |e| {
                if let Event::PointerDown { x, y, .. } = e
                    && x >= rows_rect.x
                    && x <= rows_rect.x + rows_rect.width
                    && y >= rows_rect.y + 30.0
                {
                    let idx = ((y - rows_rect.y - 30.0) / row_h) as usize;
                    if let Some(name) = names_for_handler.get(idx)
                        && let Ok(mut sel) = selected_var.lock()
                    {
                        *sel = Some(name.clone());
                    }
                }
            }),
        );
        let vars_for_key = self.variables.clone();
        let sel_for_key = self.selected_var.clone();
        renderer.register_handler(
            "keydown",
            Arc::new(move |e| {
                if let Event::KeyDown { key, .. } = e {
                    let active = sel_for_key.lock().ok().and_then(|s| s.clone());
                    if let Some(name) = active
                        && let Ok(mut map) = vars_for_key.lock()
                    {
                        let entry = map.entry(name).or_default();
                        if key == "Backspace" {
                            entry.pop();
                        } else if key.len() == 1 {
                            entry.push_str(&key);
                        }
                    }
                }
            }),
        );

        for (i, name) in names.iter().enumerate() {
            let row_y = panel_rect.y + 30.0 + i as f32 * row_h;
            if row_y + row_h > panel_rect.y + panel_rect.height {
                break;
            }
            let row = Rect::new(
                panel_rect.x + 6.0,
                row_y,
                panel_rect.width - 12.0,
                row_h - 4.0,
            );
            renderer.fill_rounded_rect(
                row,
                4.0,
                if selected.as_deref() == Some(name.as_str()) {
                    theme::hover()
                } else {
                    theme::surface_elevated()
                },
            );
            let value = vars
                .lock()
                .ok()
                .and_then(|v| v.get(name).cloned())
                .unwrap_or_default();
            let label = if value.is_empty() {
                format!("{name}: —")
            } else {
                format!("{name}: {value}")
            };
            renderer.draw_text_raw(&label, row.x + 8.0, row.y + 4.0, 12.0, p.text);
        }
        renderer.pop_vnode();
    }

    fn aria_properties(&self) -> Option<AriaProperties> {
        Some(AriaProperties::new(
            AriaRole::Region,
            "Prompt template editor",
        ))
    }
}
