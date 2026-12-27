//! InputGroup component for wrapping an Input with leading/trailing elements.
//!
//! Renders an input field with optional leading icons/labels and trailing
//! icons/buttons, all styled as a single cohesive input group.

use crate::theme;
use crate::{FONT_BASE, RADIUS_MD, SPACE_SM};
use cvkg_core::{Event, Never, Rect, Renderer, View};
use std::hash::{Hash, Hasher};
use std::sync::{
    Arc,
    atomic::{AtomicU64, Ordering},
};

fn next_widget_id() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

fn widget_hash(id: u64, name: &str) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    id.hash(&mut h);
    name.hash(&mut h);
    h.finish()
}

/// InputGroup - A wrapper that renders an input with optional leading/trailing elements.
///
/// The leading element (e.g. an icon or label) is rendered to the left of the input,
/// and the trailing element (e.g. a button or icon) is rendered to the right.
/// All elements share a single rounded border.
///
/// # Example
/// ```
/// use cvkg_components::input_group::InputGroup;
/// let group = InputGroup::new("Search...")
///     .leading("🔍")
///     .trailing("Go");
/// ```
#[derive(Clone)]
pub struct InputGroup {
    /// Stable id for persistent editing state.
    instance_id: u64,
    /// Placeholder text for the input field.
    placeholder: String,
    /// Current input value.
    value: String,
    /// Optional leading element text (icon or label).
    leading: Option<String>,
    /// Optional trailing element text (icon or button label).
    trailing: Option<String>,
    /// Whether the input is disabled.
    disabled: bool,
    /// Callback fired when the value changes.
    pub on_change: Option<Arc<dyn Fn(String) + Send + Sync>>,
    /// Callback fired with the final value on Enter or trailing-button click.
    pub on_commit: Option<Arc<dyn Fn(String) + Send + Sync>>,
}

impl InputGroup {
    /// Create a new InputGroup with the given placeholder text.
    pub fn new(placeholder: impl Into<String>) -> Self {
        Self {
            instance_id: next_widget_id(),
            placeholder: placeholder.into(),
            value: String::new(),
            leading: None,
            trailing: None,
            disabled: false,
            on_change: None,
            on_commit: None,
        }
    }

    /// Set the current input value.
    pub fn value(mut self, val: impl Into<String>) -> Self {
        self.value = val.into();
        self
    }

    /// Set the leading element text (e.g. an icon or label).
    pub fn leading(mut self, leading: impl Into<String>) -> Self {
        self.leading = Some(leading.into());
        self
    }

    /// Set the trailing element text (e.g. an icon or button label).
    pub fn trailing(mut self, trailing: impl Into<String>) -> Self {
        self.trailing = Some(trailing.into());
        self
    }

    /// Set whether the input is disabled.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Set the callback fired on every edit.
    pub fn on_change(mut self, cb: impl Fn(String) + Send + Sync + 'static) -> Self {
        self.on_change = Some(Arc::new(cb));
        self
    }

    /// Set the callback fired on Enter or trailing activation.
    pub fn on_commit(mut self, cb: impl Fn(String) + Send + Sync + 'static) -> Self {
        self.on_commit = Some(Arc::new(cb));
        self
    }
}

impl View for InputGroup {
    type Body = Never;

    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        let id = widget_hash(self.instance_id, "input_group_text");
        let (value, set_value) = cvkg_vdom::use_state(id, self.value.clone());
        let (focused, set_focused) = cvkg_vdom::use_state(id ^ 0x2468, false);
        let value = if value.is_empty() && !self.value.is_empty() && !focused {
            self.value.clone()
        } else {
            value
        };

        let world_rect = crate::to_world(renderer, rect);
        renderer.push_vnode(rect, "InputGroup");
        renderer.register_a11y("textbox", &self.placeholder);
        if !self.disabled {
            let set_down = set_focused.clone();
            renderer.register_handler("pointerdown", Arc::new(move |_| set_down(true)));
            let set_in = set_focused.clone();
            renderer.register_handler("focus", Arc::new(move |_| set_in(true)));
            renderer.register_handler("blur", Arc::new(move |_| set_focused(false)));

            let set_key = set_value.clone();
            let key_value = value.clone();
            let cb_change = self.on_change.clone();
            let cb_commit = self.on_commit.clone();
            renderer.register_handler(
                "keydown",
                Arc::new(move |event: Event| {
                    if let Event::KeyDown { key, .. } = event {
                        let next = match key.as_str() {
                            "Backspace" => {
                                let mut v = key_value.clone();
                                v.pop();
                                v
                            }
                            "Enter" => {
                                if let Some(cb) = &cb_commit {
                                    (cb)(key_value.clone());
                                }
                                return;
                            }
                            k if k.chars().count() == 1 && !k.chars().any(|c| c.is_control()) => {
                                format!("{key_value}{k}")
                            }
                            _ => return,
                        };
                        set_key(next.clone());
                        if let Some(cb) = &cb_change {
                            (cb)(next);
                        }
                    }
                }),
            );

            // Trailing adornment acts as a commit trigger when a callback exists.
            if let (Some(trail), Some(cb)) = (&self.trailing, &self.on_commit) {
                let (tw, _) = renderer.measure_text(trail, FONT_BASE);
                let trail_w = tw + SPACE_SM * 2.0;
                let commit_x = world_rect.x + rect.width - trail_w;
                let commit_y = world_rect.y;
                let commit_h = rect.height;
                let commit_cb = cb.clone();
                let commit_value = value.clone();
                renderer.register_handler(
                    "pointerclick",
                    Arc::new(move |event: Event| {
                        if let Event::PointerClick { x, y, .. } = event
                            && x >= commit_x
                            && x <= commit_x + trail_w
                            && y >= commit_y
                            && y <= commit_y + commit_h
                        {
                            (commit_cb)(commit_value.clone());
                        }
                    }),
                );
            }
        }

        let bg_color = if self.disabled {
            theme::disabled()
        } else {
            theme::surface()
        };
        let border_color = if focused {
            theme::accent()
        } else {
            theme::border()
        };

        // Outer rounded rect (the group border)
        renderer.fill_rounded_rect(rect, RADIUS_MD, bg_color);
        renderer.stroke_rounded_rect(rect, RADIUS_MD, border_color, 1.0);

        let mut input_x = rect.x;
        let _input_w = rect.width;

        // Leading element
        if let Some(ref lead) = self.leading {
            let (lw, _) = renderer.measure_text(lead, FONT_BASE);
            let lead_w = lw + SPACE_SM * 2.0;
            renderer.draw_text_raw(
                lead,
                rect.x + SPACE_SM,
                rect.y + (rect.height - FONT_BASE) / 2.0,
                FONT_BASE,
                theme::text_muted(),
            );
            input_x += lead_w;
        }

        // Trailing element
        if let Some(ref trail) = self.trailing {
            let (tw, _) = renderer.measure_text(trail, FONT_BASE);
            let trail_w = tw + SPACE_SM * 2.0;
            renderer.draw_text_raw(
                trail,
                rect.x + rect.width - trail_w + SPACE_SM,
                rect.y + (rect.height - FONT_BASE) / 2.0,
                FONT_BASE,
                theme::text_muted(),
            );
        }

        // Input text
        let display_text = if value.is_empty() {
            &self.placeholder
        } else {
            &value
        };
        let text_color = if value.is_empty() {
            theme::text_muted()
        } else {
            theme::text()
        };

        renderer.draw_text_raw(
            display_text,
            input_x + SPACE_SM,
            rect.y + (rect.height - FONT_BASE) / 2.0,
            FONT_BASE,
            text_color,
        );

        // Focus ring
        if !self.disabled {
            crate::draw_focus_ring(renderer, rect);
        }

        renderer.pop_vnode();
    }
}
