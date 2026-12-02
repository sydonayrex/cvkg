use crate::theme;
use crate::{FONT_BASE, RADIUS_SM};
use cvkg_core::{Never, Rect, Renderer, View};
use std::sync::Arc;

/// Multi-line text area with proper state management via system state.
#[derive(Clone)]
pub struct Textarea {
    pub(crate) placeholder: String,
    pub(crate) text: String,
    pub(crate) rows: usize,
    pub(crate) on_change: Arc<dyn Fn(String) + Send + Sync>,
    /// Stable id used to persist in-progress IME composition (pre-edit).
    pub(crate) state_id: u64,
}

impl Textarea {
    pub fn new(placeholder: impl Into<String>) -> Self {
        use std::hash::{Hash, Hasher};
        let mut s = std::collections::hash_map::DefaultHasher::new();
        "textarea".hash(&mut s);
        std::time::SystemTime::now().hash(&mut s);
        Self {
            placeholder: placeholder.into(),
            text: String::new(),
            rows: 3,
            on_change: Arc::new(|_| {}),
            state_id: s.finish(),
        }
    }

    pub fn value(mut self, value: impl Into<String>) -> Self {
        self.text = value.into();
        self
    }

    pub fn rows(mut self, rows: usize) -> Self {
        self.rows = rows;
        self
    }

    pub fn on_change(mut self, callback: impl Fn(String) + Send + Sync + 'static) -> Self {
        self.on_change = Arc::new(callback);
        self
    }
}

impl View for Textarea {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "Textarea");
        renderer.register_a11y("textbox", &self.placeholder);

        // Editor background
        renderer.fill_rounded_rect(rect, RADIUS_SM, theme::surface());
        renderer.stroke_rect(rect, theme::border_strong(), 1.0);

        // Draw text
        let line_height = 20.0;
        if self.text.is_empty() {
            renderer.draw_text_raw(
                &self.placeholder,
                rect.x + 8.0,
                rect.y + 8.0,
                FONT_BASE,
                theme::border_strong(),
            );
        } else {
            let lines: Vec<&str> = self.text.lines().collect();
            for (i, line) in lines.iter().enumerate() {
                let y = rect.y + 8.0 + (i as f32 * line_height);
                if y - rect.y < rect.height - 8.0 {
                    renderer.draw_text_raw(line, rect.x + 8.0, y, FONT_BASE, theme::text());
                }
            }
        }

        // Draw Cursor on last line
        let text_lines: Vec<&str> = self.text.lines().collect();
        let last_line = text_lines.last().copied().unwrap_or("");
        let (tw, _) = renderer.measure_text(last_line, FONT_BASE);
        let cursor_x = rect.x + 8.0 + tw;
        let cursor_y = rect.y + 8.0 + (text_lines.len().max(1) - 1) as f32 * line_height;

        // IME pre-edit: render in-progress composition after the last line,
        // underlined. The caret is suppressed while composing.
        let preedit = cvkg_core::load_system_state()
            .get_component_state::<cvkg_core::TextInputState>(self.state_id)
            .and_then(|arc| arc.read().ok().and_then(|g| g.preedit.clone()));
        if let Some(preedit) = preedit.as_deref().filter(|p| !p.is_empty()) {
            renderer.draw_text_raw(preedit, cursor_x, cursor_y, FONT_BASE, theme::text());
            let (pw, _) = renderer.measure_text(preedit, FONT_BASE);
            let underline_y = cursor_y + FONT_BASE + 1.0;
            renderer.draw_line(
                cursor_x,
                underline_y,
                cursor_x + pw,
                underline_y,
                theme::accent(),
                1.0,
            );
        } else {
            let _time = renderer.elapsed_time();
            renderer.draw_line(
                cursor_x,
                cursor_y,
                cursor_x,
                cursor_y + 16.0,
                theme::accent(),
                2.0,
            );
        }

        // Character count
        let count_text = format!("{} chars", self.text.len());
        let (cw, _) = renderer.measure_text(&count_text, 12.0);
        renderer.draw_text_raw(
            &count_text,
            rect.x + rect.width - cw - 8.0,
            rect.y + rect.height - 16.0,
            12.0,
            theme::text_muted(),
        );

        // Focus ring
        crate::draw_focus_ring(renderer, rect);

        // Interaction
        let on_change = self.on_change.clone();
        let text_mutex = Arc::new(std::sync::Mutex::new(self.text.clone()));

        let on_change_kd = on_change.clone();
        let text_mutex_kd = text_mutex.clone();
        renderer.register_handler(
            "keydown",
            Arc::new(move |event| {
                if let cvkg_core::Event::KeyDown { key, .. } = event {
                    let mut changed = false;
                    let mut new_text = String::new();
                    if let Ok(mut text_guard) = text_mutex_kd.lock() {
                        if key.len() == 1 {
                            text_guard.push_str(&key);
                            changed = true;
                        } else if key == "Back" || key == "Backspace" {
                            text_guard.pop();
                            changed = true;
                        } else if key == "Return" || key == "Enter" {
                            text_guard.push('\n');
                            changed = true;
                        }
                        if changed {
                            new_text = text_guard.clone();
                        }
                    }
                    if changed {
                        (on_change_kd)(new_text);
                    }
                }
            }),
        );

        let on_change_ime = on_change.clone();
        let text_mutex_ime = text_mutex.clone();
        let state_id_ime = self.state_id;
        renderer.register_handler(
            "ime",
            Arc::new(move |event| {
                if let cvkg_core::Event::Ime(composition) = event {
                    let mut new_text = String::new();
                    if let Ok(mut text_guard) = text_mutex_ime.lock() {
                        text_guard.push_str(composition.as_str());
                        new_text = text_guard.clone();
                    }
                    // Commit ends the composition preview.
                    set_preedit(state_id_ime, None);
                    (on_change_ime)(new_text);
                }
            }),
        );

        let state_id_preedit = self.state_id;
        renderer.register_handler(
            "imepreedit",
            Arc::new(move |event| {
                if let cvkg_core::Event::ImePreedit { text, .. } = event {
                    let preedit = if text.is_empty() { None } else { Some(text) };
                    set_preedit(state_id_preedit, preedit);
                }
            }),
        );

        renderer.pop_vnode();
    }

    fn intrinsic_size(
        &self,
        _renderer: &mut dyn Renderer,
        proposal: cvkg_core::SizeProposal,
    ) -> cvkg_core::Size {
        cvkg_core::Size {
            width: proposal.width.unwrap_or(300.0),
            height: proposal.height.unwrap_or(self.rows as f32 * 20.0 + 16.0),
        }
    }
}

/// Persist the in-progress IME composition for a textarea instance.
///
/// Pre-edit text is not committed, so it lives only in the
/// [`cvkg_core::TextInputState::preedit`] slot and never reaches
/// `on_change`.
fn set_preedit(state_id: u64, preedit: Option<String>) {
    cvkg_core::update_system_state(move |s| {
        let mut ns = s.clone();
        let mut st = ns
            .get_component_state::<cvkg_core::TextInputState>(state_id)
            .and_then(|arc| arc.read().ok().map(|g| g.clone()))
            .unwrap_or_default();
        st.preedit = preedit.clone();
        ns.set_component_state(state_id, st);
        ns
    });
}
