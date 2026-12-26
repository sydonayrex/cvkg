//! Narrative and comms: dialogue boxes, subtitles, choice lists and quest trackers.
//!
//! Every widget derives its colors from a theme-driven [`GamePalette`] and uses
//! `SoftwareRenderer`-safe primitives (`draw_line`, `fill_rounded_rect`,
//! `draw_linear_gradient`). Typography stays at least 12px for narrative text,
//! and every completed/selected state pairs color with a glyph or pattern cue.

use crate::{
    game::{GameInputMode, GamePalette, HudVisualStyle, hud_text_size},
    theme,
};
use cvkg_core::{Event, Never, Rect, Renderer, View, load_system_state, update_system_state};
use std::sync::{Arc, Mutex};

/// Convert a desired glyph top edge into `draw_text_raw`'s y argument.
fn baseline(top: f32, size: f32) -> f32 {
    top - size * 0.25
}

/// Draw the four chamfered corner brackets of a HUD frame.
fn chamfer_frame(renderer: &mut dyn Renderer, rect: Rect, color: [f32; 4], cut: f32, w: f32) {
    let (x0, y0) = (rect.x, rect.y);
    let (x1, y1) = (rect.x + rect.width, rect.y + rect.height);
    let c = cut.min(rect.width * 0.22).min(rect.height * 0.45);
    for (ax, ay, bx, by) in [
        (x0 + c, y0, x1 - c, y0),
        (x0 + c, y1, x1 - c, y1),
        (x0, y0 + c, x0, y1 - c),
        (x1, y0 + c, x1, y1 - c),
        (x0, y0 + c, x0 + c, y0),
        (x1 - c, y0, x1, y0 + c),
        (x0, y1 - c, x0 + c, y1),
        (x1 - c, y1, x1, y1 - c),
    ] {
        renderer.draw_line(ax, ay, bx, by, color, w);
    }
}

/// Draw a layered header band with a subtle gradient and bottom divider.
fn draw_header_band(renderer: &mut dyn Renderer, rect: Rect, p: &GamePalette, accent: [f32; 4]) {
    renderer.draw_linear_gradient(
        rect,
        theme::with_alpha(accent, 0.30),
        theme::with_alpha(p.surface, 0.92),
        0.0,
    );
    renderer.draw_line(
        rect.x + 4.0,
        rect.y + rect.height,
        rect.x + rect.width - 4.0,
        rect.y + rect.height,
        theme::with_alpha(accent, 0.75),
        1.5,
    );
}

/// Add a style-specific ornamental cue to a narrative panel.
fn draw_style_motif(
    renderer: &mut dyn Renderer,
    rect: Rect,
    style: HudVisualStyle,
    p: &GamePalette,
    accent: [f32; 4],
) {
    match style {
        HudVisualStyle::Runic => {
            let inset = Rect {
                x: rect.x + 5.0,
                y: rect.y + 5.0,
                width: (rect.width - 10.0).max(1.0),
                height: (rect.height - 10.0).max(1.0),
            };
            chamfer_frame(renderer, inset, theme::with_alpha(p.xp, 0.55), 6.0, 1.0);
            let mut x = rect.x + rect.width - 26.0;
            while x < rect.x + rect.width - 6.0 {
                renderer.draw_line(
                    x,
                    rect.y + 8.0,
                    x + 6.0,
                    rect.y + 14.0,
                    p.xp,
                    1.2,
                );
                x += 8.0;
            }
        }
        HudVisualStyle::ModularNeon => {
            let mut x = rect.x + 8.0;
            while x < rect.x + rect.width - 8.0 {
                renderer.draw_line(
                    x,
                    rect.y + rect.height - 4.0,
                    x + 10.0,
                    rect.y + rect.height - 10.0,
                    theme::with_alpha(accent, 0.5),
                    1.5,
                );
                x += 16.0;
            }
        }
        HudVisualStyle::Holographic | HudVisualStyle::Diegetic => {
            let mut y = rect.y + 8.0;
            while y < rect.y + rect.height - 6.0 {
                renderer.draw_line(
                    rect.x + 6.0,
                    y,
                    rect.x + rect.width - 6.0,
                    y,
                    theme::with_alpha(accent, 0.12),
                    1.0,
                );
                y += 8.0;
            }
        }
        HudVisualStyle::Biometric => {
            let mid = rect.y + rect.height - 10.0;
            let span = (rect.width - 16.0).max(1.0);
            let steps = 28;
            let dx = span / steps as f32;
            for i in 0..steps {
                let t = i as f32 / steps as f32;
                let t1 = (i + 1) as f32 / steps as f32;
                let amp = 6.0;
                let y0 = mid - if (0.4..0.48).contains(&t) {
                    amp
                } else if (0.48..0.56).contains(&t) {
                    -amp
                } else {
                    0.0
                };
                let y1 = mid - if (0.4..0.48).contains(&t1) {
                    amp
                } else if (0.48..0.56).contains(&t1) {
                    -amp
                } else {
                    0.0
                };
                renderer.draw_line(rect.x + 8.0 + i as f32 * dx, y0, rect.x + 8.0 + (i + 1) as f32 * dx, y1, accent, 1.2);
            }
        }
        HudVisualStyle::Competitive => {
            for i in 0..3 {
                let x = rect.x + rect.width - 34.0 + i as f32 * 8.0;
                renderer.draw_line(
                    x,
                    rect.y + rect.height - 8.0,
                    x - 6.0,
                    rect.y + rect.height - 16.0,
                    accent,
                    2.0,
                );
            }
        }
    }
}

/// Narrative dialogue box with speaker portrait medallion, name plate and
/// host-driven typewriter reveal.
///
/// Contract: `visible_chars` truncates `text` by Unicode scalar count so the
/// host can advance the typewriter at its own cadence; `is_typing()` is false
/// when all characters are visible.
#[derive(Clone)]
pub struct DialogueBox {
    /// Name of the speaking character.
    pub speaker: String,
    /// Complete dialogue line (never mutated by rendering).
    pub text: String,
    /// Number of leading characters currently revealed.
    pub visible_chars: usize,
    /// Glyph or initials drawn inside the portrait medallion.
    pub portrait_glyph: String,
    /// Palette `team` index `[0..3]` coloring the portrait medallion.
    pub portrait_role: usize,
    /// HUD visual language applied to the frame.
    pub style: HudVisualStyle,
    /// Palette resolved from `crate::theme`.
    pub palette: GamePalette,
}

impl DialogueBox {
    /// Create a dialogue box for `speaker` speaking `text`.
    pub fn new(speaker: impl Into<String>, text: impl Into<String>) -> Self {
        let speaker = speaker.into();
        let initial = speaker.chars().next().unwrap_or('?').to_string();
        Self {
            speaker,
            text: text.into(),
            visible_chars: usize::MAX,
            portrait_glyph: initial,
            portrait_role: 0,
            style: HudVisualStyle::Runic,
            palette: GamePalette::default(),
        }
    }

    /// Attach a palette.
    pub fn palette(mut self, palette: GamePalette) -> Self {
        self.palette = palette;
        self
    }

    /// Override the portrait medallion glyph.
    pub fn portrait_glyph(mut self, glyph: impl Into<String>) -> Self {
        self.portrait_glyph = glyph.into();
        self
    }

    /// Choose the `team` palette role `[0..3]` for the portrait medallion.
    pub fn portrait_role(mut self, index: usize) -> Self {
        self.portrait_role = index.min(2);
        self
    }

    /// Set how many leading characters of the dialogue are revealed.
    pub fn visible_chars(mut self, count: usize) -> Self {
        self.visible_chars = count;
        self
    }

    /// Choose the HUD visual language for the frame.
    pub fn style(mut self, style: HudVisualStyle) -> Self {
        self.style = style;
        self
    }

    /// Speaker name.
    pub fn speaker(&self) -> &str {
        &self.speaker
    }

    /// Full dialogue text.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Portrait glyph.
    pub fn portrait_initial(&self) -> &str {
        &self.portrait_glyph
    }

    /// Portion of `text` revealed by the typewriter cursor.
    pub fn displayed_text(&self) -> &str {
        let byte_end = self
            .text
            .char_indices()
            .nth(self.visible_chars)
            .map(|(i, _)| i)
            .unwrap_or(self.text.len());
        &self.text[..byte_end]
    }

    /// True while characters remain to be revealed.
    pub fn is_typing(&self) -> bool {
        self.displayed_text().chars().count() < self.text.chars().count()
    }
}

impl View for DialogueBox {
    type Body = Never;

    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.register_a11y("region", &format!("Dialogue: {}", self.speaker));
        let p = &self.palette;
        let accent = p.team[self.portrait_role.min(2)];

        renderer.fill_rounded_rect(rect, 8.0, p.surface_elevated);
        draw_header_band(
            renderer,
            Rect {
                x: rect.x + 2.0,
                y: rect.y + 2.0,
                width: (rect.width - 4.0).max(1.0),
                height: 26.0,
            },
            p,
            accent,
        );
        chamfer_frame(renderer, rect, accent, 12.0, 2.0);
        draw_style_motif(renderer, rect, self.style, p, accent);

        // Portrait medallion: chamfered octagonal plate + runic initial.
        let portrait_size = (rect.height - 28.0).clamp(40.0, 72.0);
        let portrait = Rect {
            x: rect.x + 12.0,
            y: rect.y + 34.0,
            width: portrait_size,
            height: portrait_size,
        };
        renderer.fill_rounded_rect(portrait, 8.0, p.surface);
        renderer.draw_linear_gradient(
            Rect {
                x: portrait.x + 2.0,
                y: portrait.y + 2.0,
                width: (portrait.width - 4.0).max(1.0),
                height: (portrait.height * 0.4).max(1.0),
            },
            theme::with_alpha(accent, 0.42),
            theme::with_alpha(p.surface, 0.9),
            0.0,
        );
        chamfer_frame(renderer, portrait, accent, 10.0, 2.0);
        let pg_size = 20.0;
        let (pgw, _) = renderer.measure_text(&self.portrait_glyph, pg_size);
        renderer.draw_text_raw(
            &self.portrait_glyph,
            portrait.x + (portrait.width - pgw) * 0.5,
            baseline(portrait.y + (portrait.height - pg_size) * 0.5, pg_size),
            pg_size,
            p.text,
        );
        // Non-color affiliation glyph in the medallion corner.
        renderer.draw_text_raw(
            p.team_glyph(self.portrait_role.min(2)),
            portrait.x + portrait.width - 12.0,
            baseline(portrait.y + portrait.height - 14.0, 10.0),
            10.0,
            accent,
        );

        // Speaker name plate on the header band.
        let label = format!("{} {}", p.team_glyph(self.portrait_role.min(2)), self.speaker);
        renderer.draw_text_raw(
            &label,
            rect.x + 14.0,
            baseline(rect.y + 7.0, 14.0),
            14.0,
            p.text,
        );
        let status = if self.is_typing() { "..." } else { "OK" };
        let (sw, _) = renderer.measure_text(status, 12.0);
        renderer.draw_text_raw(
            status,
            rect.x + rect.width - sw - 14.0,
            baseline(rect.y + 8.0, 12.0),
            12.0,
            accent,
        );

        // Typewriter body with word-aware wrapping into up to three lines.
        let text_x = portrait.x + portrait.width + 14.0;
        let text_w = (rect.x + rect.width - text_x - 14.0).max(12.0);
        let text_size = hud_text_size();
        let shown = self.displayed_text();
        let mut lines: Vec<String> = Vec::new();
        let mut current = String::new();
        for word in shown.split_whitespace() {
            let candidate = if current.is_empty() {
                word.to_string()
            } else {
                format!("{current} {word}")
            };
            let w = renderer.measure_text(&candidate, text_size).0;
            if w <= text_w || current.is_empty() {
                current = candidate;
            } else {
                lines.push(current);
                current = word.to_string();
            }
        }
        if !current.is_empty() {
            lines.push(current);
        }
        let max_lines = (((portrait.height - 8.0) / (text_size + 5.0)).floor() as usize).max(1);
        let shown_lines = lines.len().min(max_lines);
        // Append the typewriter cursor to the last revealed line so text
        // shaping places it adjacent to the final glyph on every backend.
        if self.is_typing() && shown_lines > 0 {
            lines[shown_lines - 1].push('_');
        }
        for (i, line) in lines.iter().take(shown_lines).enumerate() {
            renderer.draw_text_raw(
                line,
                text_x,
                baseline(portrait.y + 4.0 + i as f32 * (text_size + 5.0), text_size),
                text_size,
                p.text,
            );
        }
        // Footer progress ticks decorative band.
        let footer_y = rect.y + rect.height - 10.0;
        for i in 0..6 {
            let x = text_x + i as f32 * 14.0;
            renderer.draw_line(
                x,
                footer_y,
                x + 8.0,
                footer_y,
                theme::with_alpha(accent, 0.55),
                1.5,
            );
        }
    }
}

/// Bottom-screen subtitle strip with configurable 12–24px font size, 0–100%
/// background opacity and a high-contrast text outline.
///
/// Contract: `font_size` clamps to `[12, 24]`, `background_opacity` clamps to
/// `[0, 1]` and is applied via [`theme::with_alpha`]; the outline pass draws the
/// same glyphs offset by 1px in `palette.surface` before the foreground pass.
#[derive(Clone)]
pub struct SubtitleStrip {
    /// Subtitle line.
    pub text: String,
    /// Optional speaker tag drawn in the left band.
    pub speaker: Option<String>,
    /// Requested font size in pixels, clamped to `[12, 24]`.
    pub font_size: f32,
    /// Requested background alpha in `[0, 1]`.
    pub background_opacity: f32,
    /// Draw a high-contrast outline behind foreground text.
    pub outline: bool,
    /// Palette resolved from `crate::theme`.
    pub palette: GamePalette,
}

impl SubtitleStrip {
    /// Create a subtitle strip for `text`.
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            speaker: None,
            font_size: 16.0,
            background_opacity: 0.8,
            outline: true,
            palette: GamePalette::default(),
        }
    }

    /// Attach a palette.
    pub fn palette(mut self, palette: GamePalette) -> Self {
        self.palette = palette;
        self
    }

    /// Set the font size (clamped to 12–24px).
    pub fn font_size(mut self, size: f32) -> Self {
        self.font_size = size.clamp(12.0, 24.0);
        self
    }

    /// Set the background opacity (clamped to 0–100%).
    pub fn background_opacity(mut self, opacity: f32) -> Self {
        self.background_opacity = opacity.clamp(0.0, 1.0);
        self
    }

    /// Enable or disable the high-contrast outline pass.
    pub fn outline(mut self, enabled: bool) -> Self {
        self.outline = enabled;
        self
    }

    /// Set the optional speaker label.
    pub fn speaker(mut self, speaker: impl Into<String>) -> Self {
        self.speaker = Some(speaker.into());
        self
    }

    /// Effective font size in `[12, 24]`.
    pub fn effective_font_size(&self) -> f32 {
        self.font_size.clamp(12.0, 24.0)
    }

    /// Effective background opacity in `[0, 1]`.
    pub fn effective_opacity(&self) -> f32 {
        self.background_opacity.clamp(0.0, 1.0)
    }

    /// Whether the outline pass is enabled.
    pub fn has_outline(&self) -> bool {
        self.outline
    }
}

impl View for SubtitleStrip {
    type Body = Never;

    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.register_a11y("text", &self.text);
        let p = &self.palette;
        let size = self.effective_font_size();
        let bg_alpha = self.effective_opacity();
        let speaker_w = self
            .speaker
            .as_deref()
            .map(|s| renderer.measure_text(s, 12.0).0 + 20.0)
            .unwrap_or(0.0);

        // Layered background band with themed alpha, plus accent edge rails.
        renderer.fill_rounded_rect(
            rect,
            6.0,
            theme::with_alpha(p.surface, bg_alpha),
        );
        renderer.draw_linear_gradient(
            Rect {
                x: rect.x + 2.0,
                y: rect.y + 2.0,
                width: (rect.width - 4.0).max(1.0),
                height: (rect.height * 0.26).max(1.0),
            },
            theme::with_alpha(p.prompt, 0.22 * bg_alpha),
            theme::with_alpha(p.surface, bg_alpha),
            0.0,
        );
        renderer.draw_line(
            rect.x + 4.0,
            rect.y + rect.height - 3.0,
            rect.x + rect.width - 4.0,
            rect.y + rect.height - 3.0,
            theme::with_alpha(p.prompt, 0.8),
            2.0,
        );
        // Corner chamfers drawn as lines for the HUD silhouette.
        chamfer_frame(renderer, rect, theme::with_alpha(p.border, 0.9), 8.0, 1.2);

        let text_x = rect.x + speaker_w + 18.0;
        let top = rect.y + (rect.height - size) * 0.5;
        if let Some(speaker) = &self.speaker {
            renderer.draw_line(
                rect.x + speaker_w + 8.0,
                rect.y + 10.0,
                rect.x + speaker_w + 8.0,
                rect.y + rect.height - 10.0,
                p.prompt,
                1.5,
            );
            renderer.draw_text_raw(
                speaker,
                rect.x + 12.0,
                baseline(rect.y + (rect.height - 12.0) * 0.5, 12.0),
                12.0,
                p.prompt,
            );
        }
        // High-contrast outline: 1px offsets in dark surface, then bright text.
        if self.outline {
            for (dx, dy) in [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)] {
                renderer.draw_text_raw(
                    &self.text,
                    text_x + dx,
                    baseline(top, size) + dy,
                    size,
                    p.surface,
                );
            }
        }
        renderer.draw_text_raw(&self.text, text_x, baseline(top, size), size, p.text);
    }
}

/// Interactive dialogue choice list navigable by arrows/W-S or digit keys,
/// with pointer selection and an `on_choose` callback.
///
/// Contract: keyboard navigation wraps within `[0, len)`; Enter/Space confirm
/// the focused choice and invoke `on_choose` with its index. Focus is persisted
/// under `focus_id` so arrow keys move the visible cursor between frames.
#[derive(Clone)]
pub struct ChoiceList {
    /// Choice labels in display order.
    pub choices: Vec<String>,
    /// Initial focused choice index (synced into the persisted cursor on mount).
    pub selected: usize,
    /// Stable state key for the persisted focus cursor.
    pub focus_id: u64,
    /// Optional prompt heading above the choices.
    pub heading: String,
    /// Input device whose confirm glyph is displayed.
    pub input_mode: GameInputMode,
    /// HUD visual language applied to the frame.
    pub style: HudVisualStyle,
    /// Palette resolved from `crate::theme`.
    pub palette: GamePalette,
    /// Callback fired with the chosen index.
    pub on_choose: Option<Arc<dyn Fn(usize) + Send + Sync>>,
}

impl ChoiceList {
    /// Create a choice list from labels.
    pub fn new(choices: Vec<impl Into<String>>) -> Self {
        Self {
            choices: choices.into_iter().map(Into::into).collect(),
            selected: 0,
            focus_id: 93_301,
            heading: String::new(),
            input_mode: GameInputMode::KeyboardMouse,
            style: HudVisualStyle::Holographic,
            palette: GamePalette::default(),
            on_choose: None,
        }
    }

    /// Attach a palette (also sets the input-mode glyph set).
    pub fn palette(mut self, palette: GamePalette) -> Self {
        self.input_mode = palette.input_mode;
        self.palette = palette;
        self
    }

    /// Set the initial focused choice index.
    pub fn selected(mut self, index: usize) -> Self {
        self.selected = index.min(self.choices.len().saturating_sub(1));
        self
    }

    /// Set the stable key for the persisted focus cursor.
    pub fn focus_id(mut self, id: u64) -> Self {
        self.focus_id = id;
        self
    }

    /// Set an optional heading drawn in the top band.
    pub fn heading(mut self, heading: impl Into<String>) -> Self {
        self.heading = heading.into();
        self
    }

    /// Override the displayed input device glyph set.
    pub fn input_mode(mut self, mode: GameInputMode) -> Self {
        self.input_mode = mode;
        self
    }

    /// Choose the HUD visual language.
    pub fn style(mut self, style: HudVisualStyle) -> Self {
        self.style = style;
        self
    }

    /// Register a choice callback.
    pub fn on_choose(mut self, cb: impl Fn(usize) + Send + Sync + 'static) -> Self {
        self.on_choose = Some(Arc::new(cb));
        self
    }

    /// Number of choices.
    pub fn len(&self) -> usize {
        self.choices.len()
    }

    /// True when there are no choices.
    pub fn is_empty(&self) -> bool {
        self.choices.is_empty()
    }

    /// Currently focused index.
    pub fn selected_index(&self) -> usize {
        self.selected.min(self.choices.len().saturating_sub(1))
    }

    /// Label at `index`, if present.
    pub fn choice_text(&self, index: usize) -> &str {
        self.choices.get(index).map(String::as_str).unwrap_or("")
    }

    /// Confirm glyph for the active input device.
    pub fn confirm_glyph(&self) -> &'static str {
        self.input_mode.activate_glyph()
    }

    /// Load or initialize the persisted focus cursor for this list.
    ///
    /// Keeping focus in system state lets `ArrowDown`/`ArrowUp` move the cursor
    /// across event dispatches and renders without the host rebuilding the view.
    pub fn focus_cursor(&self) -> Arc<Mutex<usize>> {
        let state = load_system_state();
        if let Some(existing) =
            state.get_component_state::<Arc<Mutex<usize>>>(self.focus_id)
        {
            let guard = existing.read().unwrap_or_else(|e| e.into_inner());
            return guard.clone();
        }
        drop(state);
        let cursor = Arc::new(Mutex::new(self.selected_index()));
        let stored = cursor.clone();
        update_system_state(|st| {
            let mut next = st.clone();
            next.set_component_state(self.focus_id, stored.clone());
            next
        });
        cursor
    }

    /// Compute the next focused index for a navigation key.
    pub fn navigate(&self, key: &str) -> Option<usize> {
        let n = self.choices.len();
        if n == 0 {
            return None;
        }
        let cur = self.selected_index();
        match key {
            "ArrowDown" | "S" | "s" | "Down" => Some((cur + 1) % n),
            "ArrowUp" | "W" | "w" | "Up" => Some((cur + n - 1) % n),
            _ => None,
        }
    }

    /// Compute the choice index for a digit key `"1"`..`"9"`.
    pub fn digit_choice(&self, key: &str) -> Option<usize> {
        let digit = key.chars().next()?.to_digit(10)? as usize;
        if digit >= 1 && digit <= self.choices.len() {
            Some(digit - 1)
        } else {
            None
        }
    }
}

impl View for ChoiceList {
    type Body = Never;

    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        if self.choices.is_empty() {
            return;
        }
        renderer.register_a11y("listbox", "Dialogue choices");
        let p = &self.palette;
        renderer.fill_rounded_rect(rect, 8.0, p.surface_elevated);
        chamfer_frame(renderer, rect, p.border, 10.0, 1.8);
        draw_style_motif(renderer, rect, self.style, p, p.prompt);

        let heading_h = 24.0;
        if !self.heading.is_empty() {
            draw_header_band(
                renderer,
                Rect {
                    x: rect.x + 2.0,
                    y: rect.y + 2.0,
                    width: (rect.width - 4.0).max(1.0),
                    height: heading_h,
                },
                p,
                p.prompt,
            );
            renderer.draw_text_raw(
                &self.heading,
                rect.x + 14.0,
                baseline(rect.y + 6.0, 12.0),
                12.0,
                p.text,
            );
        }
        let body_y = rect.y + heading_h;
        let row_h = ((rect.height - heading_h - 12.0) / self.choices.len() as f32).max(22.0);
        let focus = self.focus_cursor();
        let selected = {
            let mut cursor = focus.lock().unwrap_or_else(|e| e.into_inner());
            *cursor = (*cursor).min(self.choices.len().saturating_sub(1));
            *cursor
        };
        for (i, label) in self.choices.iter().enumerate() {
            let row = Rect {
                x: rect.x + 8.0,
                y: body_y + i as f32 * row_h + 2.0,
                width: (rect.width - 16.0).max(1.0),
                height: (row_h - 4.0).max(10.0),
            };
            let active = i == selected;
            if active {
                renderer.draw_linear_gradient(
                    row,
                    theme::with_alpha(p.prompt, 0.35),
                    theme::with_alpha(p.surface, 0.9),
                    0.0,
                );
                chamfer_frame(renderer, row, p.focus, 6.0, 2.0);
                // Non-color focus marker: double chevron + scale accent bar.
                renderer.draw_line(
                    row.x + 10.0,
                    row.y + 5.0,
                    row.x + 16.0,
                    row.y + row.height * 0.5,
                    p.focus,
                    2.0,
                );
                renderer.draw_line(
                    row.x + 16.0,
                    row.y + row.height * 0.5,
                    row.x + 10.0,
                    row.y + row.height - 5.0,
                    p.focus,
                    2.0,
                );
            } else {
                renderer.fill_rounded_rect(row, 4.0, theme::with_alpha(p.surface_elevated, 0.85));
                renderer.draw_line(
                    row.x,
                    row.y + row.height,
                    row.x + row.width,
                    row.y + row.height,
                    theme::with_alpha(p.border, 0.8),
                    1.0,
                );
            }
            let key = self.input_mode.slot_glyph(i);
            renderer.draw_text_raw(
                &format!("[{}]", key),
                row.x + 22.0,
                baseline(row.y + (row.height - 12.0) * 0.5, 12.0),
                12.0,
                if active { p.focus } else { p.prompt },
            );
            renderer.draw_text_raw(
                label,
                row.x + 56.0,
                baseline(row.y + (row.height - 14.0) * 0.5, 14.0),
                14.0,
                p.text,
            );
            let cue = if active { ">" } else { "·" };
            let (cw, _) = renderer.measure_text(cue, 12.0);
            renderer.draw_text_raw(
                cue,
                row.x + row.width - cw - 10.0,
                baseline(row.y + (row.height - 12.0) * 0.5, 12.0),
                12.0,
                if active { p.focus } else { p.text_muted },
            );
        }
        let legend = format!("{} CONFIRM", self.confirm_glyph());
        let (lw, _) = renderer.measure_text(&legend, 10.0);
        renderer.draw_text_raw(
            &legend,
            rect.x + rect.width - lw - 14.0,
            baseline(rect.y + 6.0, 10.0),
            10.0,
            p.text_muted,
        );

        // Keyboard navigation + pointer selection + confirmation callback.
        if let Some(cb) = &self.on_choose {
            let cb = cb.clone();
            let key_cb = cb.clone();
            let snapshot = self.clone();
            let key_focus = focus.clone();
            renderer.register_handler(
                "keydown",
                Arc::new(move |event: Event| {
                    if let Event::KeyDown { key, .. } = &event {
                        if let Some(next) = snapshot.navigate(key) {
                            let mut cursor = key_focus.lock().unwrap_or_else(|e| e.into_inner());
                            *cursor = next;
                        } else if let Some(idx) = snapshot.digit_choice(key) {
                            let mut cursor = key_focus.lock().unwrap_or_else(|e| e.into_inner());
                            *cursor = idx;
                            (key_cb)(idx);
                        } else if key == "Enter" || key == " " || key == "A" {
                            let idx = *key_focus.lock().unwrap_or_else(|e| e.into_inner());
                            (key_cb)(idx);
                        }
                    }
                }),
            );
            let cb2 = cb.clone();
            let pointer_focus = focus;
            let bounds = rect;
            let body_y = body_y;
            let row_h = row_h;
            let len = self.choices.len();
            renderer.register_handler(
                "pointerclick",
                Arc::new(move |event: Event| {
                    if let Event::PointerClick { x, y, .. } = event
                        && x >= bounds.x
                        && x <= bounds.x + bounds.width
                        && y >= body_y
                        && y <= bounds.y + bounds.height
                    {
                        let idx = ((y - body_y) / row_h) as usize;
                        if idx < len {
                            *pointer_focus.lock().unwrap_or_else(|e| e.into_inner()) = idx;
                            (cb2)(idx);
                        }
                    }
                }),
            );
        }
    }
}

/// A single measurable quest objective with a non-color completion cue.
#[derive(Debug, Clone, PartialEq)]
pub struct QuestObjective {
    /// Objective description.
    pub label: String,
    /// Current progress count.
    pub current: f32,
    /// Required progress count.
    pub target: f32,
}

impl QuestObjective {
    /// Create an objective with `current` / `target` progress.
    pub fn new(label: impl Into<String>, current: f32, target: f32) -> Self {
        Self {
            label: label.into(),
            current: current.max(0.0),
            target: target.max(0.001),
        }
    }

    /// Progress ratio clamped to `[0, 1]`.
    pub fn ratio(&self) -> f32 {
        (self.current / self.target).clamp(0.0, 1.0)
    }

    /// True when the objective is finished.
    pub fn is_complete(&self) -> bool {
        self.current >= self.target
    }

    /// Glyph cue distinguishing complete (`✓`) from active (`*`).
    pub fn cue_glyph(&self) -> &'static str {
        if self.is_complete() { "✓" } else { "*" }
    }

    /// Compact counter text (`2/5`).
    pub fn counter_text(&self) -> String {
        format!("{:.0}/{:.0}", self.current, self.target)
    }
}

/// Quest tracker panel listing objective progress and completion cues.
///
/// Contract: `is_complete()` is true only when every objective is complete;
/// completion pairs a `"✓"` glyph with a themed border and `"COMPLETE"` tag.
#[derive(Clone)]
pub struct QuestTracker {
    /// Quest title drawn in the header band.
    pub title: String,
    /// Objectives in display order.
    pub objectives: Vec<QuestObjective>,
    /// HUD visual language applied to the frame.
    pub style: HudVisualStyle,
    /// Palette resolved from `crate::theme`.
    pub palette: GamePalette,
}

impl QuestTracker {
    /// Create a quest tracker titled `title`.
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            objectives: Vec::new(),
            style: HudVisualStyle::Competitive,
            palette: GamePalette::default(),
        }
    }

    /// Attach a palette.
    pub fn palette(mut self, palette: GamePalette) -> Self {
        self.palette = palette;
        self
    }

    /// Append an objective with `current` / `target` progress.
    pub fn objective(
        mut self,
        label: impl Into<String>,
        current: f32,
        target: f32,
    ) -> Self {
        self.objectives
            .push(QuestObjective::new(label, current, target));
        self
    }

    /// Choose the HUD visual language.
    pub fn style(mut self, style: HudVisualStyle) -> Self {
        self.style = style;
        self
    }

    /// Number of objectives.
    pub fn objective_count(&self) -> usize {
        self.objectives.len()
    }

    /// Mean progress ratio across all objectives (`0` when empty).
    pub fn overall_ratio(&self) -> f32 {
        if self.objectives.is_empty() {
            return 0.0;
        }
        self.objectives.iter().map(QuestObjective::ratio).sum::<f32>()
            / self.objectives.len() as f32
    }

    /// True when all objectives are complete (and at least one exists).
    pub fn is_complete(&self) -> bool {
        !self.objectives.is_empty() && self.objectives.iter().all(QuestObjective::is_complete)
    }

    /// Completion cue glyph (`"✓"` when finished, `"*"` while active).
    pub fn completion_cue(&self) -> &'static str {
        if self.is_complete() { "✓" } else { "*" }
    }
}

impl View for QuestTracker {
    type Body = Never;

    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.register_a11y("region", &format!("Quest: {}", self.title));
        let p = &self.palette;
        let accent = if self.is_complete() { p.health } else { p.xp };

        renderer.fill_rounded_rect(rect, 8.0, p.surface_elevated);
        draw_header_band(
            renderer,
            Rect {
                x: rect.x + 2.0,
                y: rect.y + 2.0,
                width: (rect.width - 4.0).max(1.0),
                height: 30.0,
            },
            p,
            accent,
        );
        chamfer_frame(renderer, rect, accent, 10.0, 2.0);
        draw_style_motif(renderer, rect, self.style, p, accent);

        renderer.draw_text_raw(
            &format!("{} {}", self.completion_cue(), self.title),
            rect.x + 12.0,
            baseline(rect.y + 8.0, 14.0),
            14.0,
            p.text,
        );
        let tag = if self.is_complete() { "COMPLETE" } else { "ACTIVE" };
        let (tw, _) = renderer.measure_text(tag, 10.0);
        renderer.draw_text_raw(
            tag,
            rect.x + rect.width - tw - 12.0,
            baseline(rect.y + 10.0, 10.0),
            10.0,
            accent,
        );

        let start_y = rect.y + 40.0;
        let row_h = ((rect.height - 52.0) / self.objectives.len().max(1) as f32).max(28.0);
        for (i, obj) in self.objectives.iter().enumerate() {
            let row_y = start_y + i as f32 * row_h;
            let done = obj.is_complete();
            let cue = obj.cue_glyph();
            renderer.draw_text_raw(
                cue,
                rect.x + 12.0,
                baseline(row_y + 2.0, 12.0),
                12.0,
                if done { p.health } else { p.prompt },
            );
            renderer.draw_text_raw(
                &obj.label,
                rect.x + 30.0,
                baseline(row_y + 2.0, 12.0),
                12.0,
                if done { p.text_muted } else { p.text },
            );
            let counter = obj.counter_text();
            let (cw, _) = renderer.measure_text(&counter, 10.0);
            renderer.draw_text_raw(
                &counter,
                rect.x + rect.width - cw - 12.0,
                baseline(row_y + 3.0, 10.0),
                10.0,
                if done { p.health } else { p.text },
            );

            // Progress bar with striped completion pattern for colorblind parity.
            let bar = Rect {
                x: rect.x + 30.0,
                y: row_y + 18.0,
                width: (rect.width - 42.0).max(8.0),
                height: 6.0,
            };
            renderer.fill_rounded_rect(bar, 2.0, p.track);
            let fill_w = bar.width * obj.ratio();
            renderer.fill_rounded_rect(
                Rect {
                    x: bar.x,
                    y: bar.y,
                    width: fill_w,
                    height: bar.height,
                },
                2.0,
                if done { p.health } else { p.prompt },
            );
            if done {
                let mut x = bar.x + 10.0;
                while x < bar.x + fill_w - 2.0 {
                    renderer.draw_line(
                        x,
                        bar.y + 1.0,
                        (x - 4.0).max(bar.x + 1.0),
                        bar.y + bar.height - 1.0,
                        p.surface,
                        1.2,
                    );
                    x += 18.0;
                }
            }
        }
    }
}
