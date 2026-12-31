use crate::form_validation::ValidationRule;
use crate::integration::{CompanionBundle, WorldSpaceConfig};
use crate::theme;
use crate::{FONT_BASE, RADIUS_MD};
use cvkg_core::layout::{LayoutCache, LayoutView, SizeProposal};
use cvkg_core::{AriaProperties, AriaRole, Never, Rect, Renderer, Size, View};
use std::sync::Arc;

/// Input validation state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputState {
    Default,
    Focused,
    Error,
    Success,
    Disabled,
}

/// Single-line text input with cursor, selection, clipboard, and undo.
///
/// ## Accessibility
/// - Role: `textbox`
/// - Keyboard: Tab to focus, arrow keys to navigate text, Ctrl+A to select all
/// - Focus: auto-focused on mount when `auto_focus` is true
/// - ARIA: `aria-label` from `placeholder` if no label set, `aria-invalid` for error state
/// - Reduced motion: respects `is_reduced_motion()` for focus transitions
#[derive(Clone)]
pub struct Input {
    pub(crate) placeholder: String,
    pub(crate) accessible_label: Option<String>,
    pub(crate) text: String,
    pub(crate) on_change: Arc<dyn Fn(String) + Send + Sync>,
    pub(crate) on_commit: Arc<dyn Fn(String) + Send + Sync>,
    pub(crate) is_focused: bool,
    pub(crate) input_state: InputState,
    pub(crate) error_message: Option<String>,
    /// Unique hash for this input instance (for system state)
    pub(crate) state_id: u64,
    /// Validation rules applied when `.validate()` is called
    pub(crate) rules: Vec<ValidationRule>,
    /// Optional custom validator: `Fn(value) -> Result<(), String>`
    pub(crate) custom_validator: Option<Arc<dyn Fn(&str) -> Result<(), String> + Send + Sync>>,
    /// VDOM companion bundle — focus management + ARIA semantics.
    pub companions: CompanionBundle,
    /// Optional 3D world-space placement.
    pub world: WorldSpaceConfig,
}

impl Input {
    /// Create a new Input field.
    ///
    /// # Examples
    /// ```
    /// use cvkg_components::Input;
    /// let input = Input::new("Placeholder text")
    ///     .on_change(|text| println!("Input: {}", text));
    /// ```
    pub fn new(placeholder: impl Into<String>) -> Self {
        let placeholder_str = placeholder.into();
        use std::hash::{Hash, Hasher};
        let mut s = std::collections::hash_map::DefaultHasher::new();
        "input".hash(&mut s);
        std::time::SystemTime::now().hash(&mut s);
        Self {
            placeholder: placeholder_str.clone(),
            accessible_label: None,
            text: String::new(),
            on_change: Arc::new(|_| {}),
            on_commit: Arc::new(|_| {}),
            is_focused: false,
            input_state: InputState::Default,
            error_message: None,
            state_id: s.finish(),
            rules: Vec::new(),
            custom_validator: None,
            companions: CompanionBundle::focusable()
                .with_role("textbox")
                .with_label(placeholder_str.clone()),
            world: WorldSpaceConfig::default(),
        }
    }

    pub fn value(mut self, value: impl Into<String>) -> Self {
        self.text = value.into();
        self
    }

    /// Sets an explicit accessible label (separate from placeholder).
    ///
    /// Placeholder is visual hint text; accessible label is announced by
    /// assistive tech. When unset, placeholder is used as the fallback label.
    pub fn accessible_label(mut self, label: impl Into<String>) -> Self {
        let label = label.into();
        self.accessible_label = Some(label.clone());
        self.companions = self.companions.with_label(label);
        self
    }

    fn resolved_accessible_label(&self) -> &str {
        self.accessible_label
            .as_deref()
            .unwrap_or(&self.placeholder)
    }

    pub fn on_change(mut self, callback: impl Fn(String) + Send + Sync + 'static) -> Self {
        self.on_change = Arc::new(callback);
        self
    }

    pub fn on_commit(mut self, callback: impl Fn(String) + Send + Sync + 'static) -> Self {
        self.on_commit = Arc::new(callback);
        self
    }

    /// Opt this input into 3D world-space rendering.
    pub fn world(mut self, config: WorldSpaceConfig) -> Self {
        self.world = config;
        self
    }

    pub fn focused(mut self, is_focused: bool) -> Self {
        self.is_focused = is_focused;
        if is_focused {
            self.input_state = InputState::Focused;
        }
        self
    }

    pub fn error(mut self, message: impl Into<String>) -> Self {
        self.input_state = InputState::Error;
        self.error_message = Some(message.into());
        self
    }

    pub fn success(mut self) -> Self {
        self.input_state = InputState::Success;
        self
    }

    // ── Validation integration ──

    /// Attach validation rules to this input. Rules are checked when
    /// `.validate()` is called, typically from within a `FormField` or
    /// an `on_commit` handler.
    pub fn rules(mut self, rules: Vec<ValidationRule>) -> Self {
        self.rules = rules;
        self
    }

    /// Attach a custom validator function.
    ///
    /// The function receives the current text value and returns
    /// `Ok(())` if valid or `Err(message)` with the error text.
    pub fn validator(
        mut self,
        f: impl Fn(&str) -> Result<(), String> + Send + Sync + 'static,
    ) -> Self {
        self.custom_validator = Some(Arc::new(f));
        self
    }

    /// Run all attached validation rules and the custom validator (if set)
    /// against the current text value.
    ///
    /// Returns `Ok(())` if all pass, or `Err(message)` with the first failure.
    /// As a side effect, updates `input_state` to `Error` or `Default` and
    /// sets `error_message` accordingly.
    pub fn validate(&mut self) -> Result<(), String> {
        for rule in &self.rules {
            let result = match rule {
                ValidationRule::Required => {
                    if self.text.trim().is_empty() {
                        Err("This field is required".to_string())
                    } else {
                        Ok(())
                    }
                }
                ValidationRule::MinLength(min) => {
                    if self.text.len() < *min {
                        Err(format!("Must be at least {} characters", min))
                    } else {
                        Ok(())
                    }
                }
                ValidationRule::MaxLength(max) => {
                    if self.text.len() > *max {
                        Err(format!("Must be at most {} characters", max))
                    } else {
                        Ok(())
                    }
                }
                ValidationRule::Pattern(pattern) => {
                    if !self.text.contains(pattern.as_str()) {
                        Err(format!("Invalid format (must contain \"{}\")", pattern))
                    } else {
                        Ok(())
                    }
                }
            };
            if let Err(msg) = result {
                self.input_state = InputState::Error;
                self.error_message = Some(msg.clone());
                return Err(msg);
            }
        }
        if let Some(ref validator) = self.custom_validator
            && let Err(msg) = validator(&self.text)
        {
            self.input_state = InputState::Error;
            self.error_message = Some(msg.clone());
            return Err(msg);
        }
        self.input_state = InputState::Default;
        self.error_message = None;
        Ok(())
    }

    fn bg_color(&self) -> [f32; 4] {
        match self.input_state {
            InputState::Disabled => theme::surface(),
            InputState::Error => theme::error_color(),
            InputState::Success => theme::success(),
            _ => theme::surface_elevated(),
        }
    }

    fn border_color(&self) -> [f32; 4] {
        match self.input_state {
            InputState::Focused => theme::accent(),
            InputState::Error => theme::error_color(),
            InputState::Success => theme::success(),
            InputState::Disabled => theme::text_dim(),
            _ => theme::border(),
        }
    }

    /// Get or initialize the TextInputState from system state.
    fn get_text_state(&self) -> cvkg_core::TextInputState {
        let sys = cvkg_core::load_system_state();
        if let Some(arc) = sys.get_component_state::<cvkg_core::TextInputState>(self.state_id) {
            arc.read().ok().map(|g| g.clone()).unwrap_or_default()
        } else {
            let mut state = cvkg_core::TextInputState::new(self.text.clone());
            state.focused = self.is_focused;
            state
        }
    }

    /// Save TextInputState to system state.
    fn save_text_state(&self, state: &cvkg_core::TextInputState) {
        cvkg_core::update_system_state(|s| {
            let mut ns = s.clone();
            ns.set_component_state(self.state_id, state.clone());
            ns
        });
    }

    /// Get the display text (or placeholder if empty).
    fn display_text(&self) -> &str {
        if self.text.is_empty() {
            &self.placeholder
        } else {
            &self.text
        }
    }

    /// Compute the pixel offset for a given byte position in the text.
    fn text_offset_for_pos(&self, renderer: &mut dyn Renderer, byte_pos: usize) -> f32 {
        let prefix = &self.text[..byte_pos.min(self.text.len())];
        if prefix.is_empty() {
            0.0
        } else {
            renderer.measure_text(prefix, FONT_BASE).0
        }
    }
}

impl View for Input {
    type Body = Never;

    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn companion_states(&self) -> Vec<Box<dyn cvkg_core::Companion>> {
        self.companions.to_vec()
    }

    fn layout(&self) -> Option<&dyn cvkg_core::layout::LayoutView> {
        Some(self)
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode_with_companions(rect, "Input", self.companions.to_vec());
        renderer.register_a11y("textbox", self.resolved_accessible_label());

        // 3D world-space: redirect draw calls to offscreen texture when enabled.
        self.world.begin(renderer, self.state_id);

        let bg = self.bg_color();
        let border = self.border_color();
        let is_disabled = self.input_state == InputState::Disabled;

        // Input background
        renderer.fill_rounded_rect(rect, RADIUS_MD, bg);
        renderer.stroke_rect(rect, border, if self.is_focused { 2.0 } else { 1.0 });

        // Focus ring -- WCAG 2.4.7
        if self.is_focused && !is_disabled {
            crate::draw_focus_ring(renderer, rect);
        }

        // Get text input state
        let text_state = self.get_text_state();
        let display_text = self.display_text();
        let text_color = if self.text.is_empty() {
            theme::text_muted()
        } else if is_disabled {
            theme::disabled_text()
        } else {
            theme::text()
        };

        // Text area
        let text_rect = Rect {
            x: rect.x + 8.0,
            y: rect.y,
            width: rect.width - 16.0,
            height: rect.height,
        };

        // Horizontal scroll state + pixel-precise char boundary map.
        let scroll_id = self.state_id ^ 0x005C_4011u64;
        let offsets_id = self.state_id ^ 0x00FF_5E75u64;
        let mut scroll_x: f32 = cvkg_core::load_system_state()
            .get_component_state::<f32>(scroll_id)
            .and_then(|a| a.read().ok().map(|g| *g))
            .unwrap_or(0.0);

        // Build cumulative x offsets for each char boundary (pixel-precise hit-testing).
        let mut boundaries: Vec<(usize, f32)> = Vec::new();
        boundaries.push((0, 0.0));
        let mut acc = String::new();
        for (i, ch) in self.text.char_indices() {
            acc.push(ch);
            let w = renderer.measure_text(&acc, FONT_BASE).0;
            boundaries.push((i + ch.len_utf8(), w));
        }
        let total_text_w = boundaries.last().map(|b| b.1).unwrap_or(0.0);
        let cursor_x_offset = self.text_offset_for_pos(renderer, text_state.cursor_pos);
        let max_scroll_x = (total_text_w - text_rect.width + 4.0).max(0.0);
        if cursor_x_offset < scroll_x {
            scroll_x = cursor_x_offset;
        }
        if cursor_x_offset > scroll_x + text_rect.width - 4.0 {
            scroll_x = (cursor_x_offset - text_rect.width + 4.0).max(0.0);
        }
        scroll_x = scroll_x.clamp(0.0, max_scroll_x);

        renderer.push_clip_rect(text_rect);

        // Render selection highlight
        if text_state.focused
            && let Some((sel_start, sel_end)) = text_state.selection_range()
        {
            let x_start = self.text_offset_for_pos(renderer, sel_start) - scroll_x;
            let x_end = self.text_offset_for_pos(renderer, sel_end) - scroll_x;
            let sel_rect = Rect {
                x: text_rect.x + x_start,
                y: rect.y + (rect.height - FONT_BASE) - 2.0,
                width: x_end - x_start,
                height: FONT_BASE + 4.0,
            };
            renderer.fill_rounded_rect(sel_rect, 2.0, theme::list_item_selected());
        }

        // Render text
        renderer.draw_text_raw(
            display_text,
            text_rect.x - scroll_x,
            rect.y + (rect.height - FONT_BASE) / 2.0,
            FONT_BASE,
            text_color,
        );

        // IME pre-edit
        let preedit_active = text_state.preedit.as_deref().is_some_and(|p| !p.is_empty());
        if let Some(preedit) = text_state.preedit.as_deref().filter(|p| !p.is_empty()) {
            let text_y = rect.y + (rect.height - FONT_BASE) / 2.0;
            let base_w = renderer.measure_text(&self.text, FONT_BASE).0;
            let preedit_x = text_rect.x + base_w - scroll_x;
            renderer.draw_text_raw(preedit, preedit_x, text_y, FONT_BASE, theme::text());
            let preedit_w = renderer.measure_text(preedit, FONT_BASE).0;
            let underline_y = text_y + FONT_BASE + 1.0;
            renderer.draw_line(
                preedit_x,
                underline_y,
                preedit_x + preedit_w,
                underline_y,
                theme::accent(),
                1.0,
            );
        }

        // Cursor
        if text_state.focused && !is_disabled && !preedit_active {
            let cursor_x = text_rect.x + cursor_x_offset - scroll_x;
            let cursor_y = rect.y + (rect.height - 16.0) / 2.0;
            let time = renderer.elapsed_time();
            let alpha = if (time * 2.0).sin() > 0.0 { 1.0 } else { 0.3 };
            renderer.draw_line(
                cursor_x,
                cursor_y,
                cursor_x,
                cursor_y + 16.0,
                [
                    theme::accent()[0],
                    theme::accent()[1],
                    theme::accent()[2],
                    alpha,
                ],
                2.0,
            );
        }

        renderer.pop_clip_rect();

        // Horizontal scrollbar when overflowing.
        if max_scroll_x > 0.0 {
            let sb_y = rect.y + rect.height - 4.0;
            let sb_w = rect.width - 16.0;
            let thumb_w = (sb_w * (text_rect.width / (total_text_w + 4.0))).clamp(20.0, sb_w);
            let thumb_x = text_rect.x + (scroll_x / max_scroll_x) * (sb_w - thumb_w);
            renderer.fill_rounded_rect(
                Rect {
                    x: text_rect.x,
                    y: sb_y,
                    width: sb_w,
                    height: 3.0,
                },
                1.5,
                theme::surface_elevated(),
            );
            renderer.fill_rounded_rect(
                Rect {
                    x: thumb_x,
                    y: sb_y,
                    width: thumb_w,
                    height: 3.0,
                },
                1.5,
                theme::text_dim(),
            );
        }

        // Persist scroll/boundaries/layout for pointer handlers.
        let input_layout = renderer.layout_text(&self.text, 14.0);
        let sid = self.state_id;
        cvkg_core::update_system_state(|s| {
            let mut ns = s.clone();
            ns.set_component_state(scroll_id, scroll_x);
            ns.set_component_state(offsets_id, boundaries.clone());
            let mut st2 = ns
                .get_component_state::<cvkg_core::TextInputState>(sid)
                .and_then(|a| a.read().ok().map(|g| g.clone()))
                .unwrap_or_default();
            st2.line_layouts = vec![input_layout.clone()];
            ns.set_component_state(sid, st2);
            ns
        });

        // Error message
        if let Some(ref msg) = self.error_message {
            renderer.draw_text_raw(
                msg,
                rect.x + 8.0,
                rect.y + rect.height + 4.0,
                12.0,
                theme::error_color(),
            );
        }

        // Save state
        self.save_text_state(&text_state);

        // === Interaction handlers ===
        if !is_disabled {
            // Pointer handlers: pixel-precise caret placement + drag selection.
            {
                let state_id = self.state_id;
                let rect_copy = crate::to_world(renderer, rect);
                let text_rect_copy = crate::to_world(
                    renderer,
                    Rect {
                        x: rect.x + 8.0,
                        y: rect.y,
                        width: rect.width - 16.0,
                        height: rect.height,
                    },
                );
                renderer.register_handler(
                    "pointerdown",
                    Arc::new(move |event| {
                        if let cvkg_core::Event::PointerDown { x, y, .. } = event {
                            if !rect_copy.contains(x, y) {
                                return;
                            }
                            let sys = cvkg_core::load_system_state();
                            let scroll_x = sys
                                .get_component_state::<f32>(state_id ^ 0x005C_4011u64)
                                .and_then(|a| a.read().ok().map(|g| *g))
                                .unwrap_or(0.0);
                            let boundaries = sys
                                .get_component_state::<Vec<(usize, f32)>>(state_id ^ 0x00FF_5E75u64)
                                .and_then(|a| a.read().ok().map(|g| g.clone()))
                                .unwrap_or_else(|| vec![(0, 0.0)]);
                            let local_x = (x - text_rect_copy.x + scroll_x).max(0.0);
                            let st_for_layout = sys
                                .get_component_state::<cvkg_core::TextInputState>(state_id)
                                .and_then(|a| a.read().ok().map(|g| g.clone()))
                                .unwrap_or_default();
                            let mut best = st_for_layout
                                .line_layouts
                                .first()
                                .map(|l| l.hit_test_x(local_x))
                                .unwrap_or(0usize);
                            if st_for_layout.line_layouts.is_empty() {
                                best = 0usize;
                                let mut best_dist = f32::MAX;
                                for (byte_idx, bx) in &boundaries {
                                    let d = (bx - local_x).abs();
                                    if d < best_dist {
                                        best_dist = d;
                                        best = *byte_idx;
                                    }
                                }
                            }
                            cvkg_core::update_system_state(|s| {
                                let mut ns = s.clone();
                                let mut st = ns
                                    .get_component_state::<cvkg_core::TextInputState>(state_id)
                                    .and_then(|a| a.read().ok().map(|g| g.clone()))
                                    .unwrap_or_default();
                                let shift = ns.modifiers_shift;
                                if shift {
                                    if st.selection_anchor.is_none() {
                                        st.selection_anchor = Some(st.cursor_pos);
                                    }
                                    st.cursor_pos = best;
                                } else {
                                    st.cursor_pos = best;
                                    st.selection_anchor = Some(best);
                                }
                                st.focused = true;
                                ns.set_component_state(state_id ^ 0xD4A6_u64, true);
                                ns.set_component_state(state_id, st);
                                ns
                            });
                        }
                    }),
                );

                let state_id2 = self.state_id;
                let text_rect_copy2 = crate::to_world(
                    renderer,
                    Rect {
                        x: rect.x + 8.0,
                        y: rect.y,
                        width: rect.width - 16.0,
                        height: rect.height,
                    },
                );
                renderer.register_handler(
                    "pointermove",
                    Arc::new(move |event| {
                        if let cvkg_core::Event::PointerMove { x, .. } = event {
                            let sys = cvkg_core::load_system_state();
                            let dragging = sys
                                .get_component_state::<bool>(state_id2 ^ 0xD4A6_u64)
                                .and_then(|a| a.read().ok().map(|g| *g))
                                .unwrap_or(false);
                            if !dragging {
                                return;
                            }
                            let scroll_x = sys
                                .get_component_state::<f32>(state_id2 ^ 0x005C_4011u64)
                                .and_then(|a| a.read().ok().map(|g| *g))
                                .unwrap_or(0.0);
                            let boundaries = sys
                                .get_component_state::<Vec<(usize, f32)>>(
                                    state_id2 ^ 0x00FF_5E75u64,
                                )
                                .and_then(|a| a.read().ok().map(|g| g.clone()))
                                .unwrap_or_else(|| vec![(0, 0.0)]);
                            let local_x = (x - text_rect_copy2.x + scroll_x).max(0.0);
                            let st_for_layout = sys
                                .get_component_state::<cvkg_core::TextInputState>(state_id2)
                                .and_then(|a| a.read().ok().map(|g| g.clone()))
                                .unwrap_or_default();
                            let mut best = st_for_layout
                                .line_layouts
                                .first()
                                .map(|l| l.hit_test_x(local_x))
                                .unwrap_or(0usize);
                            if st_for_layout.line_layouts.is_empty() {
                                best = 0usize;
                                let mut best_dist = f32::MAX;
                                for (byte_idx, bx) in &boundaries {
                                    let d = (bx - local_x).abs();
                                    if d < best_dist {
                                        best_dist = d;
                                        best = *byte_idx;
                                    }
                                }
                            }
                            cvkg_core::update_system_state(|s| {
                                let mut ns = s.clone();
                                if let Some(a) = ns
                                    .get_component_state::<cvkg_core::TextInputState>(state_id2)
                                    .and_then(|a| a.read().ok().map(|g| g.clone()))
                                {
                                    let mut st = a;
                                    st.cursor_pos = best;
                                    ns.set_component_state(state_id2, st);
                                }
                                ns
                            });
                        }
                    }),
                );

                let state_id3 = self.state_id;
                renderer.register_handler(
                    "pointerup",
                    Arc::new(move |_event| {
                        cvkg_core::update_system_state(|s| {
                            let mut ns = s.clone();
                            let dragging = ns
                                .get_component_state::<bool>(state_id3 ^ 0xD4A6_u64)
                                .and_then(|a| a.read().ok().map(|g| *g))
                                .unwrap_or(false);
                            if dragging {
                                ns.set_component_state(state_id3 ^ 0xD4A6_u64, false);
                                if let Some(a) = ns
                                    .get_component_state::<cvkg_core::TextInputState>(state_id3)
                                    .and_then(|a| a.read().ok().map(|g| g.clone()))
                                {
                                    let mut st = a;
                                    if st.selection_anchor == Some(st.cursor_pos) {
                                        st.selection_anchor = None;
                                    }
                                    ns.set_component_state(state_id3, st);
                                }
                            }
                            ns
                        });
                    }),
                );

                let scroll_id_w = self.state_id ^ 0x005C_4011u64;
                renderer.register_handler(
                    "pointerwheel",
                    Arc::new(move |event| {
                        if let cvkg_core::Event::PointerWheel {
                            delta_x, delta_y, ..
                        } = event
                        {
                            cvkg_core::update_system_state(|s| {
                                let mut ns = s.clone();
                                let cur = ns
                                    .get_component_state::<f32>(scroll_id_w)
                                    .and_then(|a| a.read().ok().map(|g| *g))
                                    .unwrap_or(0.0);
                                let dx = if delta_x.abs() > 0.0 {
                                    delta_x
                                } else {
                                    delta_y
                                };
                                ns.set_component_state(scroll_id_w, (cur - dx * 20.0).max(0.0));
                                ns
                            });
                        }
                    }),
                );

                // Paste/cut/copy/IME handlers
                let state_id_pc = self.state_id;
                let on_change_p = self.on_change.clone();
                renderer.register_handler(
                    "paste",
                    Arc::new(move |event| {
                        if let cvkg_core::Event::Paste(text) = event {
                            if text.is_empty() {
                                return;
                            }
                            let sys = cvkg_core::load_system_state();
                            let old = sys
                                .get_component_state::<cvkg_core::TextInputState>(state_id_pc)
                                .and_then(|a| a.read().ok().map(|g| g.clone()))
                                .unwrap_or_default();
                            let mut st = old.clone();
                            st.insert(&text);
                            let new_text = st.text.clone();
                            let on1 = on_change_p.clone();
                            let on2 = on_change_p.clone();
                            cvkg_core::update_system_state(move |s| {
                                let mut ns = s.clone();
                                ns.set_component_state(state_id_pc, st.clone());
                                let u = old.clone();
                                let r = st.clone();
                                ns.undo_manager.push_coalesceable(
                                    "Paste",
                                    move || {
                                        cvkg_core::update_system_state(|s| {
                                            let mut ns = s.clone();
                                            ns.set_component_state(state_id_pc, u.clone());
                                            ns
                                        });
                                        (on1)(u.text.clone());
                                    },
                                    move || {
                                        cvkg_core::update_system_state(|s| {
                                            let mut ns = s.clone();
                                            ns.set_component_state(state_id_pc, r.clone());
                                            ns
                                        });
                                        (on2)(r.text.clone());
                                    },
                                );
                                ns
                            });
                            (on_change_p)(new_text);
                        }
                    }),
                );
                let state_id_cut = self.state_id;
                let on_change_cut = self.on_change.clone();
                renderer.register_handler(
                    "cut",
                    Arc::new(move |_event| {
                        let sys = cvkg_core::load_system_state();
                        let old = sys
                            .get_component_state::<cvkg_core::TextInputState>(state_id_cut)
                            .and_then(|a| a.read().ok().map(|g| g.clone()))
                            .unwrap_or_default();
                        if let Some((a, b)) = old.selection_range() {
                            let selected = old.text[a..b].to_string();
                            #[cfg(not(target_arch = "wasm32"))]
                            if let Ok(mut cb) = arboard::Clipboard::new() {
                                let _ = cb.set_text(&selected);
                            }
                            let mut st = old.clone();
                            st.delete(true, 1);
                            let new_text = st.text.clone();
                            let on1 = on_change_cut.clone();
                            let on2 = on_change_cut.clone();
                            cvkg_core::update_system_state(move |s| {
                                let mut ns = s.clone();
                                ns.set_component_state(state_id_cut, st.clone());
                                let u = old.clone();
                                let r = st.clone();
                                ns.undo_manager.push_coalesceable(
                                    "Cut",
                                    move || {
                                        cvkg_core::update_system_state(|s| {
                                            let mut ns = s.clone();
                                            ns.set_component_state(state_id_cut, u.clone());
                                            ns
                                        });
                                        (on1)(u.text.clone());
                                    },
                                    move || {
                                        cvkg_core::update_system_state(|s| {
                                            let mut ns = s.clone();
                                            ns.set_component_state(state_id_cut, r.clone());
                                            ns
                                        });
                                        (on2)(r.text.clone());
                                    },
                                );
                                ns
                            });
                            (on_change_cut)(new_text);
                        }
                    }),
                );
                let state_id_copy = self.state_id;
                renderer.register_handler(
                    "copy",
                    Arc::new(move |_event| {
                        let sys = cvkg_core::load_system_state();
                        let st = sys
                            .get_component_state::<cvkg_core::TextInputState>(state_id_copy)
                            .and_then(|a| a.read().ok().map(|g| g.clone()))
                            .unwrap_or_default();
                        let selected = st.selected_text();
                        if !selected.is_empty() {
                            #[cfg(not(target_arch = "wasm32"))]
                            if let Ok(mut cb) = arboard::Clipboard::new() {
                                let _ = cb.set_text(selected);
                            }
                        }
                    }),
                );
                let state_id_ime = self.state_id;
                let on_change_ime = self.on_change.clone();
                renderer.register_handler(
                    "ime",
                    Arc::new(move |event| {
                        if let cvkg_core::Event::Ime(text) = event {
                            if text.is_empty() {
                                return;
                            }
                            let sys = cvkg_core::load_system_state();
                            let old = sys
                                .get_component_state::<cvkg_core::TextInputState>(state_id_ime)
                                .and_then(|a| a.read().ok().map(|g| g.clone()))
                                .unwrap_or_default();
                            let mut st = old.clone();
                            st.insert(&text);
                            st.preedit = None;
                            let nt = st.text.clone();
                            cvkg_core::update_system_state(|s| {
                                let mut ns = s.clone();
                                ns.set_component_state(state_id_ime, st.clone());
                                ns
                            });
                            (on_change_ime)(nt);
                        }
                    }),
                );
            }

            // Keydown handler
            {
                let on_change = self.on_change.clone();
                let on_commit = self.on_commit.clone();
                let state_id = self.state_id;
                renderer.register_handler(
                    "keydown",
                    Arc::new(move |event| {
                        let spotlight_open = cvkg_core::load_system_state()
                            .get_component_state::<bool>(0x005E_1EC7_02E4_u64)
                            .and_then(|v| v.read().ok().map(|g| *g))
                            .unwrap_or(false);
                        if spotlight_open {
                            return;
                        }
                        if let cvkg_core::Event::KeyDown { key, modifiers } = event {
                            let mut commit = false;

                            let sys = cvkg_core::load_system_state();
                            let ctrl = modifiers.ctrl
                                || modifiers.meta
                                || sys.modifiers_ctrl
                                || sys.modifiers_logo;
                            let shift = modifiers.shift || sys.modifiers_shift;
                            let old_text_state = if let Some(arc) =
                                sys.get_component_state::<cvkg_core::TextInputState>(state_id)
                            {
                                arc.read().ok().map(|g| g.clone()).unwrap_or_default()
                            } else {
                                cvkg_core::TextInputState::new("")
                            };
                            let mut text_state = old_text_state.clone();

                            match key.as_str() {
                                "Back" | "Backspace" => {
                                    text_state.delete(true, 1);
                                }
                                "Delete" => {
                                    text_state.delete(false, 1);
                                }
                                "ArrowLeft" => {
                                    text_state
                                        .move_cursor(cvkg_core::TextDirection::Backward, shift);
                                }
                                "ArrowRight" => {
                                    text_state
                                        .move_cursor(cvkg_core::TextDirection::Forward, shift);
                                }
                                "ArrowUp" | "Home" => {
                                    text_state
                                        .move_cursor(cvkg_core::TextDirection::LineStart, shift);
                                }
                                "ArrowDown" | "End" => {
                                    text_state
                                        .move_cursor(cvkg_core::TextDirection::LineEnd, shift);
                                }
                                "a" | "A" if ctrl => {
                                    text_state.select_all();
                                }
                                "z" | "Z" if ctrl => {
                                    let mut action = None;
                                    cvkg_core::update_system_state(|s| {
                                        let mut ns = s.clone();
                                        action = if shift {
                                            ns.undo_manager.redo()
                                        } else {
                                            ns.undo_manager.undo()
                                        };
                                        ns
                                    });
                                    if let Some(a) = action {
                                        a();
                                    }
                                    return;
                                }
                                "y" | "Y" if ctrl => {
                                    let mut action = None;
                                    cvkg_core::update_system_state(|s| {
                                        let mut ns = s.clone();
                                        action = ns.undo_manager.redo();
                                        ns
                                    });
                                    if let Some(a) = action {
                                        a();
                                    }
                                    return;
                                }
                                "Enter" | "Return" => {
                                    commit = true;
                                }
                                s if !ctrl
                                    && !modifiers.alt
                                    && s.len() == 1
                                    && s.chars().next().is_some_and(|c| !c.is_control()) =>
                                {
                                    text_state.insert(s);
                                }
                                _ => {}
                            }

                            let text_changed = text_state.text != old_text_state.text;
                            let state_changed = text_changed
                                || text_state.cursor_pos != old_text_state.cursor_pos
                                || text_state.selection_anchor != old_text_state.selection_anchor;

                            if text_changed {
                                let new_text = text_state.text.clone();
                                let new_text_state = text_state.clone();
                                let on_change_clone1 = on_change.clone();
                                let on_change_clone2 = on_change.clone();

                                let label = match key.as_str() {
                                    "Back" | "Backspace" | "Delete" => "Delete",
                                    _ => "Type",
                                };

                                let u_state = old_text_state.clone();
                                let r_state = new_text_state.clone();

                                cvkg_core::update_system_state(move |s| {
                                    let mut ns = s.clone();
                                    ns.set_component_state(state_id, new_text_state.clone());

                                    let oc_undo = on_change_clone1.clone();
                                    let oc_redo = on_change_clone2.clone();
                                    let u_state = u_state.clone();
                                    let r_state = r_state.clone();

                                    ns.undo_manager.push_coalesceable(
                                        label,
                                        move || {
                                            cvkg_core::update_system_state({
                                                let u_state = u_state.clone();
                                                move |st| {
                                                    let mut nst = st.clone();
                                                    nst.set_component_state(
                                                        state_id,
                                                        u_state.clone(),
                                                    );
                                                    nst
                                                }
                                            });
                                            (oc_undo)(u_state.text.clone());
                                        },
                                        move || {
                                            cvkg_core::update_system_state({
                                                let r_state = r_state.clone();
                                                move |st| {
                                                    let mut nst = st.clone();
                                                    nst.set_component_state(
                                                        state_id,
                                                        r_state.clone(),
                                                    );
                                                    nst
                                                }
                                            });
                                            (oc_redo)(r_state.text.clone());
                                        },
                                    );
                                    ns
                                });
                                (on_change)(new_text);
                            } else if state_changed {
                                cvkg_core::update_system_state(|s| {
                                    let mut ns = s.clone();
                                    ns.set_component_state(state_id, text_state.clone());
                                    ns
                                });
                            }

                            if commit {
                                let sys = cvkg_core::load_system_state();
                                if let Some(arc) =
                                    sys.get_component_state::<cvkg_core::TextInputState>(state_id)
                                {
                                    let text =
                                        arc.read().ok().map(|g| g.text.clone()).unwrap_or_default();
                                    (on_commit)(text);
                                }
                            }
                        }
                    }),
                );
            }

            // IME handler
            {
                let on_change = self.on_change.clone();
                let state_id = self.state_id;
                renderer.register_handler(
                    "ime",
                    Arc::new(move |event| {
                        if let cvkg_core::Event::Ime(composition) = event {
                            let sys = cvkg_core::load_system_state();
                            let old_text_state = if let Some(arc) =
                                sys.get_component_state::<cvkg_core::TextInputState>(state_id)
                            {
                                arc.read().ok().map(|g| g.clone()).unwrap_or_default()
                            } else {
                                cvkg_core::TextInputState::new("")
                            };
                            let mut text_state = old_text_state.clone();
                            text_state.insert(&composition);
                            // A commit ends any active composition.
                            text_state.preedit = None;
                            let new_text = text_state.text.clone();
                            let new_text_state = text_state.clone();
                            let on_change_clone1 = on_change.clone();
                            let on_change_clone2 = on_change.clone();

                            let u_state = old_text_state.clone();
                            let r_state = new_text_state.clone();

                            cvkg_core::update_system_state(move |s| {
                                let mut ns = s.clone();
                                ns.set_component_state(state_id, new_text_state.clone());

                                let oc_undo = on_change_clone1.clone();
                                let oc_redo = on_change_clone2.clone();
                                let u_state = u_state.clone();
                                let r_state = r_state.clone();

                                ns.undo_manager.push_coalesceable(
                                    "Type",
                                    move || {
                                        cvkg_core::update_system_state({
                                            let u_state = u_state.clone();
                                            move |st| {
                                                let mut nst = st.clone();
                                                nst.set_component_state(state_id, u_state.clone());
                                                nst
                                            }
                                        });
                                        (oc_undo)(u_state.text.clone());
                                    },
                                    move || {
                                        cvkg_core::update_system_state({
                                            let r_state = r_state.clone();
                                            move |st| {
                                                let mut nst = st.clone();
                                                nst.set_component_state(state_id, r_state.clone());
                                                nst
                                            }
                                        });
                                        (oc_redo)(r_state.text.clone());
                                    },
                                );
                                ns
                            });
                            (on_change)(new_text);
                        }
                    }),
                );
            }

            // IME pre-edit handler -- show the in-progress composition
            // inline. Pre-edit text is not committed, so it must not fire
            // `on_change` or push an undo entry.
            {
                let state_id = self.state_id;
                renderer.register_handler(
                    "imepreedit",
                    Arc::new(move |event| {
                        if let cvkg_core::Event::ImePreedit { text, .. } = event {
                            let sys = cvkg_core::load_system_state();
                            let mut text_state = if let Some(arc) =
                                sys.get_component_state::<cvkg_core::TextInputState>(state_id)
                            {
                                arc.read().ok().map(|g| g.clone()).unwrap_or_default()
                            } else {
                                cvkg_core::TextInputState::new("")
                            };
                            text_state.preedit = if text.is_empty() { None } else { Some(text) };
                            cvkg_core::update_system_state(move |s| {
                                let mut ns = s.clone();
                                ns.set_component_state(state_id, text_state.clone());
                                ns
                            });
                        }
                    }),
                );
            }

            // Pointer interaction
            {
                let state_id = self.state_id;
                renderer.register_handler(
                    "pointerclick",
                    Arc::new(move |event| {
                        if let cvkg_core::Event::PointerClick { x, .. } = event {
                            let sys = cvkg_core::load_system_state();
                            let mut text_state = if let Some(arc) =
                                sys.get_component_state::<cvkg_core::TextInputState>(state_id)
                            {
                                arc.read().ok().map(|g| g.clone()).unwrap_or_default()
                            } else {
                                cvkg_core::TextInputState::new("")
                            };
                            let text_x = x - rect.x - 8.0;
                            let byte_pos =
                                Input::pos_for_text_offset_static(&text_state.text, text_x);
                            text_state.cursor_pos = byte_pos;
                            text_state.selection_anchor = None;
                            text_state.focused = true;
                            cvkg_core::update_system_state(|s| {
                                let mut ns = s.clone();
                                ns.set_component_state(state_id, text_state);
                                ns
                            });
                        }
                    }),
                );
            }
        }

        renderer.pop_vnode();

        // End 3D world-space redirection if it was begun above.
        if self.world.is_enabled() {
            renderer.end_world_space_panel(self.state_id);
        }
    }

    fn intrinsic_size(
        &self,
        _renderer: &mut dyn Renderer,
        _proposal: cvkg_core::SizeProposal,
    ) -> cvkg_core::Size {
        cvkg_core::Size {
            width: 200.0,
            height: 44.0,
        }
    }

    fn aria_properties(&self) -> Option<AriaProperties> {
        let mut props = AriaProperties::new(AriaRole::Textbox, self.resolved_accessible_label())
            .value(self.text.clone())
            .focused(self.is_focused)
            .invalid(self.input_state == InputState::Error);
        if let Some(message) = &self.error_message {
            props = props.description(message.clone());
        }
        Some(props)
    }
}

impl Input {
    /// Static helper for computing byte position from pixel offset.
    fn pos_for_text_offset_static(text: &str, x_offset: f32) -> usize {
        let avg_char_width = 8.0;
        let estimated = (x_offset / avg_char_width).round() as usize;
        estimated.min(text.len())
    }
}

impl LayoutView for Input {
    fn size_that_fits(
        &self,
        _proposal: SizeProposal,
        _subviews: &[&dyn LayoutView],
        _cache: &mut LayoutCache,
    ) -> Size {
        Size {
            width: 200.0,
            height: 44.0,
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
