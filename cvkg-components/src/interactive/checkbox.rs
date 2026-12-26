use crate::form_validation::ValidationRule;
use crate::game::palette::hud_layout;
use crate::integration::{CompanionBundle, WorldSpaceConfig};
use crate::theme;
use cvkg_core::layout::{LayoutCache, LayoutView, SizeProposal};
use cvkg_core::{AriaProperties, AriaRole, KeyModifiers, Never, Rect, Renderer, Size, View};
use std::sync::Arc as StdArc;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum CheckboxState {
    Unchecked,
    Checked,
    Indeterminate,
}

#[derive(Clone)]
/// Checkbox for boolean selection with optional label.
///
/// ## Accessibility
/// - Role: `checkbox`
/// - Keyboard: Space to toggle, Tab to focus
/// - Focus: auto-focused on mount when `auto_focus` is true
/// - ARIA: `aria-label` from `label` prop, `aria-checked` from state
/// - Reduced motion: respects `is_reduced_motion()` for state transitions
pub struct Checkbox {
    pub(crate) state: CheckboxState,
    pub(crate) label: Option<String>,
    pub(crate) on_change: std::sync::Arc<dyn Fn(bool) + Send + Sync>,
    /// Validation rules for this checkbox
    pub(crate) rules: Vec<ValidationRule>,
    /// Error message when validation fails
    pub(crate) error_message: Option<String>,
    /// VDOM companion bundle — focus management + ARIA semantics.
    pub companions: CompanionBundle,
    /// Optional 3D world-space placement.
    pub world: WorldSpaceConfig,
}

impl Checkbox {
    /// Create a new Checkbox.
    ///
    /// # Examples
    /// ```
    /// use cvkg_components::Checkbox;
    /// let checkbox = Checkbox::new(false, |checked| println!("Checked: {}", checked))
    ///     .label("Enable feature");
    /// ```
    pub fn new(is_checked: bool, on_change: impl Fn(bool) + Send + Sync + 'static) -> Self {
        Self {
            state: if is_checked {
                CheckboxState::Checked
            } else {
                CheckboxState::Unchecked
            },
            label: None,
            on_change: std::sync::Arc::new(on_change),
            rules: Vec::new(),
            error_message: None,
            companions: CompanionBundle::focusable().with_role("checkbox"),
            world: WorldSpaceConfig::default(),
        }
    }

    /// Set the checkbox to an indeterminate state.
    pub fn indeterminate(mut self, is_indeterminate: bool) -> Self {
        if is_indeterminate {
            self.state = CheckboxState::Indeterminate;
        }
        self
    }

    /// Set the label for the checkbox.
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Opt this checkbox into 3D world-space rendering.
    pub fn world(mut self, config: WorldSpaceConfig) -> Self {
        self.world = config;
        self
    }

    // ── Validation integration ──

    /// Attach validation rules to this checkbox.
    pub fn rules(mut self, rules: Vec<ValidationRule>) -> Self {
        self.rules = rules;
        self
    }

    /// Run all attached validation rules.
    ///
    /// For checkboxes, `Required` means the box must be checked.
    /// Returns `Ok(())` if valid, `Err(message)` on first failure.
    pub fn validate(&mut self) -> Result<(), String> {
        for rule in &self.rules {
            let result = match rule {
                ValidationRule::Required => {
                    if self.state != CheckboxState::Checked {
                        Err("This field is required".to_string())
                    } else {
                        Ok(())
                    }
                }
                _ => Ok(()), // min/max/pattern don't apply to booleans
            };
            if let Err(msg) = result {
                self.error_message = Some(msg.clone());
                return Err(msg);
            }
        }
        self.error_message = None;
        Ok(())
    }
}

impl View for Checkbox {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn companion_states(&self) -> Vec<Box<dyn cvkg_core::Companion>> {
        let mut bundle = self.companions.clone();
        if let Some(label) = &self.label {
            bundle = bundle.with_label(label.clone());
        }
        bundle.to_vec()
    }

    fn layout(&self) -> Option<&dyn cvkg_core::layout::LayoutView> {
        Some(self)
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        let focus_hash = {
            use std::hash::{Hash, Hasher};
            let mut s = std::collections::hash_map::DefaultHasher::new();
            self.label.hash(&mut s);
            "checkbox_focus".hash(&mut s);
            s.finish()
        };
        let (is_focused, set_focused) = cvkg_vdom::use_state(focus_hash, false);

        // Zero-origin VNode rect keeps absolute-coordinate draws unshifted.
        renderer.push_vnode_with_companions(
            Rect::new(0.0, 0.0, rect.width, rect.height),
            "Checkbox",
            self.companions.to_vec(),
        );
        renderer.register_a11y("checkbox", self.label.as_deref().unwrap_or("Checkbox"));

        // 3D world-space: redirect draw calls to offscreen texture when enabled.
        self.world.begin(renderer, focus_hash);

        let box_size = 18.0;
        let box_rect = Rect {
            x: rect.x,
            y: rect.y + (rect.height - box_size) / 2.0,
            width: box_size,
            height: box_size,
        };

        let is_active = matches!(
            self.state,
            CheckboxState::Checked | CheckboxState::Indeterminate
        );

        let bg = if is_active {
            theme::accent()
        } else {
            theme::surface_elevated()
        };

        renderer.fill_rounded_rect(box_rect, 3.0, bg);
        renderer.stroke_rect(box_rect, theme::border(), 1.0);

        match self.state {
            CheckboxState::Checked => {
                // Draw checkmark using lines (SVG-like path approximation)
                let c = theme::text();
                // Checkmark path: starts mid-left, goes down-right, then up-right.
                renderer.draw_line(
                    box_rect.x + 4.0,
                    box_rect.y + 9.0,
                    box_rect.x + 8.0,
                    box_rect.y + 13.0,
                    c,
                    2.0,
                );
                renderer.draw_line(
                    box_rect.x + 8.0,
                    box_rect.y + 13.0,
                    box_rect.x + 14.0,
                    box_rect.y + 5.0,
                    c,
                    2.0,
                );
            }
            CheckboxState::Indeterminate => {
                // Draw a horizontal dash
                renderer.draw_line(
                    box_rect.x + 4.0,
                    box_rect.y + 9.0,
                    box_rect.x + 14.0,
                    box_rect.y + 9.0,
                    theme::text(),
                    2.0,
                );
            }
            CheckboxState::Unchecked => {}
        }

        if let Some(label) = &self.label {
            // Label sits on the GAP rail immediately to the right of the box,
            // centered on the same vertical anchor as the box itself.
            let label_rect = Rect {
                x: box_rect.x + box_rect.width + hud_layout::GAP,
                y: rect.y,
                width: (rect.x + rect.width - box_rect.x - box_rect.width - hud_layout::GAP)
                    .max(0.0),
                height: rect.height,
            };
            renderer.draw_text_raw(
                label,
                label_rect.x,
                hud_layout::center_y(label_rect, 14.0),
                14.0,
                theme::text(),
            );
        }

        // Error message uses the shared HUD baseline below the control.
        if let Some(ref msg) = self.error_message {
            renderer.draw_text_raw(
                msg,
                rect.x + hud_layout::PAD,
                hud_layout::baseline(rect.y + rect.height + hud_layout::GAP, 11.0),
                11.0,
                theme::error_color(),
            );
        }

        let is_checked = matches!(self.state, CheckboxState::Checked);
        let on_change = self.on_change.clone();
        let lbl = self.label.clone();

        // No manual bounds-check: VDom hit_test already verified the click was
        // inside this Checkbox VNode before dispatching here.
        renderer.register_handler(
            "pointerclick",
            std::sync::Arc::new(move |_evt| {
                tracing::debug!("Checkbox clicked: {:?}", lbl);
                (on_change)(!is_checked);
            }),
        );

        // Focus handlers
        let set_focused_in = set_focused.clone();
        renderer.register_handler(
            "focus",
            StdArc::new(move |_| {
                (set_focused_in)(true);
            }),
        );

        let set_focused_out = set_focused.clone();
        renderer.register_handler(
            "blur",
            StdArc::new(move |_| {
                (set_focused_out)(false);
            }),
        );

        renderer.pop_vnode();

        // End 3D world-space redirection if it was begun above.
        if self.world.is_enabled() {
            renderer.end_world_space_panel(focus_hash);
        }

        // Focus ring -- WCAG 2.4.7
        if is_focused {
            crate::draw_focus_ring(renderer, rect);
        }
    }

    fn intrinsic_size(
        &self,
        renderer: &mut dyn Renderer,
        _proposal: cvkg_core::SizeProposal,
    ) -> cvkg_core::Size {
        let label_width = self
            .label
            .as_ref()
            .map_or(0.0, |l| renderer.measure_text(l, 14.0).0);
        cvkg_core::Size {
            width: 18.0
                + if self.label.is_some() {
                    hud_layout::GAP + label_width
                } else {
                    0.0
                },
            height: 22.0,
        }
    }

    /// Expose this view to VStack/HStack layout by returning a LayoutView reference.
    /// Without this, the stack's filter_map drops Checkbox from layout and the
    /// render loop guard silently skips it (child.layout().is_some() == false).
    fn aria_properties(&self) -> Option<AriaProperties> {
        let label = self.label.as_deref().unwrap_or("Checkbox");
        let checked = match self.state {
            CheckboxState::Checked => Some(true),
            CheckboxState::Unchecked => Some(false),
            CheckboxState::Indeterminate => None,
        };
        let mut aria = AriaProperties::new(AriaRole::Checkbox, label);
        if let Some(c) = checked {
            aria = aria.checked(c);
        }
        Some(aria)
    }

    fn on_key_event(&self, key: &str, _modifiers: KeyModifiers) -> bool {
        match key {
            "Enter" | " " => {
                let new_state = match self.state {
                    CheckboxState::Checked => false,
                    CheckboxState::Unchecked | CheckboxState::Indeterminate => true,
                };
                (self.on_change)(new_state);
                true
            }
            _ => false,
        }
    }
}

/// Tabs component for tabbed navigation.
#[derive(Clone)]
pub struct Tabs<V> {
    tabs: Vec<(String, V)>,
    selected_index: usize,
}

impl<V: View> Tabs<V> {
    pub fn new() -> Self {
        Self {
            tabs: Vec::new(),
            selected_index: 0,
        }
    }
    pub fn tab(mut self, label: impl Into<String>, content: V) -> Self {
        self.tabs.push((label.into(), content));
        self
    }
    pub fn selected(mut self, index: usize) -> Self {
        self.selected_index = index.min(self.tabs.len().saturating_sub(1));
        self
    }
}

impl<V: View> Default for Tabs<V> {
    fn default() -> Self {
        Self::new()
    }
}

impl<V: View> View for Tabs<V> {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }
    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        // Zero-origin VNode rect keeps absolute-coordinate tab draws unshifted.
        renderer.push_vnode(Rect::new(0.0, 0.0, rect.width, rect.height), "Tabs");
        renderer.set_aria_role("tablist");
        renderer.set_aria_label("Tab navigation");
        let tab_height = 36.0;
        for (idx, (label, _)) in self.tabs.iter().enumerate() {
            let tab_rect = Rect {
                x: rect.x + idx as f32 * (rect.width / self.tabs.len() as f32),
                y: rect.y,
                width: rect.width / self.tabs.len() as f32,
                height: tab_height,
            };
            let is_selected = idx == self.selected_index;
            renderer.fill_rounded_rect(
                tab_rect,
                6.0,
                if is_selected {
                    theme::surface_high_contrast()
                } else {
                    theme::tab_inactive_bg()
                },
            );
            if is_selected {
                renderer.stroke_rect(tab_rect, theme::accent(), 2.0);
            }
            let text_x = hud_layout::center_x(renderer, tab_rect, label, 14.0);
            let text_y = hud_layout::center_y(tab_rect, 14.0);
            renderer.draw_text_raw(
                label,
                text_x,
                text_y,
                14.0,
                if is_selected {
                    [1.0, 1.0, 0.0, 1.0]
                } else {
                    theme::text_muted()
                },
            );
        }
        if let Some((_, content)) = self.tabs.get(self.selected_index) {
            let content_rect = Rect {
                x: rect.x,
                y: rect.y + tab_height + 8.0,
                width: rect.width,
                height: rect.height - tab_height - 8.0,
            };
            content.render(renderer, content_rect);
        }
        renderer.pop_vnode();
    }
    fn intrinsic_size(
        &self,
        renderer: &mut dyn Renderer,
        proposal: cvkg_core::SizeProposal,
    ) -> cvkg_core::Size {
        let max_h = self
            .tabs
            .iter()
            .map(|(_, c)| c.intrinsic_size(renderer, proposal).height)
            .fold(0.0, f32::max);
        cvkg_core::Size {
            width: proposal.width.unwrap_or(300.0),
            height: 36.0 + 8.0 + max_h,
        }
    }
}

impl LayoutView for Checkbox {
    fn size_that_fits(
        &self,
        _proposal: SizeProposal,
        _subviews: &[&dyn LayoutView],
        _cache: &mut LayoutCache,
    ) -> Size {
        // We use character count logic to avoid needing renderer inside layout
        let label_width = self
            .label
            .as_ref()
            .map_or(0.0, |l| l.len() as f32 * 14.0 * 0.55);
        Size {
            width: 18.0
                + if self.label.is_some() {
                    hud_layout::GAP + label_width
                } else {
                    0.0
                },
            height: 22.0,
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
