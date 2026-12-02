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
        renderer.register_a11y("textbox", &self.placeholder);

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

        // Render selection highlight
        if text_state.focused
            && let Some((sel_start, sel_end)) = text_state.selection_range()
        {
            let x_start = self.text_offset_for_pos(renderer, sel_start);
            let x_end = self.text_offset_for_pos(renderer, sel_end);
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
            text_rect.x,
            rect.y + (rect.height - FONT_BASE) / 2.0,
            FONT_BASE,
            text_color,
        );

        // IME pre-edit: render the in-progress composition after the
        // committed text, underlined so it is visually distinct. The caret
        // is suppressed while composing.
        let preedit_active = text_state.preedit.as_deref().is_some_and(|p| !p.is_empty());
        if let Some(preedit) = text_state.preedit.as_deref().filter(|p| !p.is_empty()) {
            let text_y = rect.y + (rect.height - FONT_BASE) / 2.0;
            let base_w = renderer.measure_text(&self.text, FONT_BASE).0;
            let preedit_x = text_rect.x + base_w;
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

        // Render cursor (blinking), suppressed during IME composition.
        if text_state.focused && !is_disabled && !preedit_active {
            let cursor_x_offset = self.text_offset_for_pos(renderer, text_state.cursor_pos);
            let cursor_x = text_rect.x + cursor_x_offset;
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
            // Keydown handler
            {
                let on_change = self.on_change.clone();
                let on_commit = self.on_commit.clone();
                let state_id = self.state_id;
                renderer.register_handler(
                    "keydown",
                    Arc::new(move |event| {
                        if let cvkg_core::Event::KeyDown { key, .. } = event {
                            let mut changed = false;
                            let mut commit = false;

                            let sys = cvkg_core::load_system_state();
                            let old_text_state = if let Some(arc) =
                                sys.get_component_state::<cvkg_core::TextInputState>(state_id)
                            {
                                arc.read().ok().map(|g| g.clone()).unwrap_or_default()
                            } else {
                                cvkg_core::TextInputState::new("")
                            };
                            let mut text_state = old_text_state.clone();

                            match key.as_str() {
                                s if s.len() == 1
                                    && !s.chars().next().expect("unexpected None").is_control() =>
                                {
                                    text_state.insert(s);
                                    changed = true;
                                }
                                "Back" | "Backspace" => {
                                    text_state.delete(true, 1);
                                    changed = true;
                                }
                                "Delete" => {
                                    text_state.delete(false, 1);
                                    changed = true;
                                }
                                "ArrowLeft" => {
                                    text_state
                                        .move_cursor(cvkg_core::TextDirection::Backward, false);
                                }
                                "ArrowRight" => {
                                    text_state
                                        .move_cursor(cvkg_core::TextDirection::Forward, false);
                                }
                                "ArrowUp" | "Home" => {
                                    text_state
                                        .move_cursor(cvkg_core::TextDirection::LineStart, false);
                                }
                                "ArrowDown" | "End" => {
                                    text_state
                                        .move_cursor(cvkg_core::TextDirection::LineEnd, false);
                                }
                                "Enter" | "Return" => {
                                    commit = true;
                                }
                                _ => {}
                            }

                            if changed {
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
        let mut props = AriaProperties::new(AriaRole::Textbox, &self.placeholder)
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
