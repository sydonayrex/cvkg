//! Split button combining a primary action with a dropdown of secondary actions.
//!
//! The primary region triggers `actions[0]`; a 24px right chevron region
//! separated by a 1px divider toggles a [`DropdownMenu`] containing the
//! remaining actions. All colors come from [`crate::theme`].

use crate::dropdown_menu::{DropdownItem, DropdownMenu};
use crate::theme;
use cvkg_core::{
    AriaProperties, AriaRole, Event, Never, Rect, Renderer, View, load_system_state,
    update_system_state,
};
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

/// Button with a primary action and a chevron menu of alternate actions.
#[derive(Clone)]
pub struct SplitButton {
    /// Primary button label.
    pub label: String,
    /// `(label, callback)` pairs; index 0 is the primary action.
    pub actions: Vec<(String, Arc<dyn Fn() + Send + Sync>)>,
}

impl std::fmt::Debug for SplitButton {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SplitButton")
            .field("label", &self.label)
            .field(
                "actions",
                &self.actions.iter().map(|(l, _)| l).collect::<Vec<_>>(),
            )
            .finish()
    }
}

impl SplitButton {
    /// Stable key for the chevron menu open state.
    fn state_key(&self) -> u64 {
        let mut h = DefaultHasher::new();
        "split_button".hash(&mut h);
        self.label.hash(&mut h);
        self.actions.len().hash(&mut h);
        h.finish()
    }

    /// Toggle the chevron menu state, returning the new value.
    pub fn toggle_menu(&self) -> bool {
        let key = self.state_key();
        let current = {
            let s = load_system_state();
            s.get_component_state::<bool>(key)
                .and_then(|v| v.read().ok().map(|g| *g))
                .unwrap_or(false)
        };
        let next = !current;
        update_system_state(move |s| {
            let mut s = s.clone();
            s.set_component_state(key, next);
            s
        });
        next
    }
}

impl View for SplitButton {
    type Body = Never;

    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn aria_properties(&self) -> Option<AriaProperties> {
        Some(AriaProperties::new(AriaRole::Button, self.label.clone()).expanded(false))
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        let btn = Rect::new(
            rect.x,
            rect.y,
            rect.width.min(260.0),
            32.0_f32.min(rect.height),
        );
        let chevron_w = 24.0;
        let primary = Rect::new(
            btn.x,
            btn.y,
            (btn.width - chevron_w - 1.0).max(0.0),
            btn.height,
        );
        let chevron = Rect::new(btn.x + btn.width - chevron_w, btn.y, chevron_w, btn.height);
        let text = theme::text();
        let border = theme::border_strong();

        renderer.push_clip_rect(rect);
        renderer.fill_rect(primary, theme::with_alpha(theme::accent(), 0.18));
        renderer.fill_rect(chevron, theme::with_alpha(theme::accent(), 0.10));
        renderer.draw_line(chevron.x, btn.y, chevron.x, btn.y + btn.height, border, 1.0);
        renderer.draw_line(
            btn.x,
            btn.y + btn.height - 1.0,
            btn.x + btn.width,
            btn.y + btn.height - 1.0,
            border,
            1.0,
        );
        renderer.draw_text_raw(&self.label, primary.x + 12.0, btn.y + 21.0, 13.0, text);
        renderer.draw_text_raw("v", chevron.x + 7.0, btn.y + 21.0, 11.0, theme::accent());

        if let Some((_, primary_cb)) = self.actions.first() {
            let cb = primary_cb.clone();
            renderer.register_handler(
                "pointerdown",
                Arc::new(move |event: Event| {
                    if let Event::PointerDown { x, y, .. } = event
                        && primary.contains(x, y)
                    {
                        cb();
                    }
                }),
            );
        }
        let key = self.state_key();
        let cr = chevron;
        renderer.register_handler(
            "pointerdown",
            Arc::new(move |event: Event| {
                if let Event::PointerDown { x, y, .. } = event
                    && cr.contains(x, y)
                {
                    let current = {
                        let s = load_system_state();
                        s.get_component_state::<bool>(key)
                            .and_then(|v| v.read().ok().map(|g| *g))
                            .unwrap_or(false)
                    };
                    let next = !current;
                    update_system_state(move |s| {
                        let mut s = s.clone();
                        s.set_component_state(key, next);
                        s
                    });
                }
            }),
        );

        let is_open = {
            let s = load_system_state();
            s.get_component_state::<bool>(key)
                .and_then(|v| v.read().ok().map(|g| *g))
                .unwrap_or(false)
        };
        if is_open && self.actions.len() > 1 && rect.height > btn.height + 20.0 {
            let items: Vec<DropdownItem> = self.actions[1..]
                .iter()
                .map(|(label, cb)| {
                    let c = cb.clone();
                    DropdownItem::new(label.clone(), move || c())
                })
                .collect();
            let menu = DropdownMenu::new(crate::Text::new(""), items).is_open(true);
            // Zero-height trigger rect positions the panel 4px below the button.
            menu.render(
                renderer,
                Rect::new(btn.x, btn.y + btn.height, btn.width, 0.0),
            );
        }
        if rect.height > btn.height + 20.0 && !is_open {
            renderer.draw_text_raw(
                "Primary action  |  chevron for more",
                btn.x + 4.0,
                btn.y + btn.height + 16.0,
                10.0,
                theme::text_muted(),
            );
        }
        renderer.pop_clip_rect();
    }
}
