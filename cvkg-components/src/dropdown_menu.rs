use crate::menu_list::{MenuAction, MenuKey, MenuList, MenuState};
use crate::theme;
use crate::{FONT_BASE, RADIUS_MD, RADIUS_SM};
use cvkg_core::{Event, KeyModifiers, Never, Rect, Renderer, View};
use std::sync::{Arc, Mutex};

/// System-state hash key for the dropdown open/close state.
/// Distinct from `SPOTLIGHT_OPEN_HASH` so dropdown and ⌘K palette never fight
/// over the same modal flag.
const DROPDOWN_OPEN_HASH: u64 = 0xD00_0004;

/// An item in a dropdown menu.
#[derive(Clone)]
pub struct DropdownItem {
    /// The label text displayed for this item.
    pub label: String,
    /// Callback fired when the item is clicked.
    pub on_click: Arc<dyn Fn() + Send + Sync>,
    /// Optional icon text rendered to the left of the label.
    pub icon: Option<String>,
    /// Optional shortcut text rendered to the right (e.g. "⌘C").
    pub shortcut: Option<String>,
    /// If true, renders a divider line instead of a clickable row.
    pub is_divider: bool,
}

impl DropdownItem {
    /// Creates a new clickable dropdown item with the given label and callback.
    pub fn new(label: impl Into<String>, on_click: impl Fn() + Send + Sync + 'static) -> Self {
        Self {
            label: label.into(),
            on_click: Arc::new(on_click),
            icon: None,
            shortcut: None,
            is_divider: false,
        }
    }

    /// Sets an optional icon (rendered to the left of the label).
    pub fn icon(mut self, icon: impl Into<String>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// Sets optional shortcut text (rendered to the right, e.g. "⌘C").
    pub fn shortcut(mut self, shortcut: impl Into<String>) -> Self {
        self.shortcut = Some(shortcut.into());
        self
    }

    /// Marks this item as a divider line.
    pub fn divider(mut self) -> Self {
        self.is_divider = true;
        self
    }
}

/// A dropdown menu that opens below a trigger view.
pub struct DropdownMenu<T: View> {
    /// The trigger view. Clicking it toggles the dropdown.
    pub trigger: T,
    /// The items to display in the dropdown.
    pub items: Vec<DropdownItem>,
    /// Whether the dropdown is currently open.
    pub is_open: bool,
    /// Shared keyboard-navigation controller from `menu_list`.
    menu_state: Option<Arc<Mutex<MenuState>>>,
}

impl<T: View> DropdownMenu<T> {
    /// Creates a new DropdownMenu with the given trigger and items.
    pub fn new(trigger: T, items: Vec<DropdownItem>) -> Self {
        Self {
            trigger,
            items,
            is_open: false,
            menu_state: None,
        }
    }

    /// Sets the open state.
    pub fn is_open(mut self, open: bool) -> Self {
        self.is_open = open;
        self
    }

    /// Attach a [`MenuState`] keyboard-navigation controller.
    pub fn menu_state(mut self, state: MenuState) -> Self {
        self.menu_state = Some(Arc::new(Mutex::new(state)));
        self
    }

    /// Build keyboard navigation state from a [`MenuList`] of sections.
    pub fn menu_list(mut self, list: MenuList) -> Self {
        self.menu_state = Some(Arc::new(Mutex::new(MenuState::new(list.items()))));
        self
    }

    fn menu_key(key: &str) -> Option<MenuKey> {
        match key {
            "ArrowUp" | "Up" => Some(MenuKey::Up),
            "ArrowDown" | "Down" => Some(MenuKey::Down),
            "Enter" | "Return" => Some(MenuKey::Enter),
            "Escape" | "Esc" => Some(MenuKey::Escape),
            _ => None,
        }
    }
}

impl<T: View> View for DropdownMenu<T> {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        // Own the hit-test node for both the trigger and the floating panel.
        let base_world = renderer.current_translation();
        renderer.push_vnode(rect, "DropdownMenu");
        let root_world = renderer.current_translation();

        // Render the trigger inline at the given rect
        self.trigger.render(renderer, rect);

        // Toggle open/close on trigger click
        let trigger_rect = rect.offset(base_world.x, base_world.y);
        renderer.register_handler(
            "pointerdown",
            Arc::new(move |event| {
                if let Event::PointerDown { x, y, .. } = event
                    && trigger_rect.contains(x, y)
                {
                    cvkg_core::update_system_state(move |s| {
                        let mut s = s.clone();
                        let current: bool = s
                            .get_component_state::<bool>(DROPDOWN_OPEN_HASH)
                            .and_then(|v| v.read().ok().map(|g| *g))
                            .unwrap_or(false);
                        s.set_component_state(DROPDOWN_OPEN_HASH, !current);
                        s
                    });
                }
            }),
        );

        // Read open state from system state
        let open: bool = cvkg_core::load_system_state()
            .get_component_state::<bool>(DROPDOWN_OPEN_HASH)
            .and_then(|v| v.read().ok().map(|v| *v))
            .unwrap_or(self.is_open);

        if !open {
            renderer.pop_vnode();
            return;
        }

        // ── Dropdown panel positioned below the trigger ──
        let item_height = 32.0;
        let divider_height = 8.0;
        let panel_width: f32 = 200.0;
        let panel_height: f32 = self
            .items
            .iter()
            .map(|item| {
                if item.is_divider {
                    divider_height
                } else {
                    item_height
                }
            })
            .sum::<f32>()
            + 16.0; // padding

        // Panel node layout is relative to the DropdownMenu node, while its
        // drawing coordinates below are local to the panel's own origin.
        let panel_node_rect = Rect {
            x: 0.0,
            y: rect.height + 4.0,
            width: panel_width,
            height: panel_height,
        };
        renderer.push_vnode(panel_node_rect, "DropdownMenuPanel");
        // Compute the panel's world rect from the trigger's world position so
        // both VDOM/software translation and direct MockRenderer-style tests
        // (where push_vnode is a no-op) agree.
        let panel_world = Rect {
            x: trigger_rect.x,
            y: trigger_rect.y + rect.height + 4.0,
            width: panel_width,
            height: panel_height,
        };
        let panel_rect = Rect {
            x: 0.0,
            y: 0.0,
            width: panel_width,
            height: panel_height,
        };

        // Full-viewport backdrop child (inserted before the panel so the panel
        // stays on top in hit-testing).
        let backdrop = renderer
            .viewport_size()
            .offset(-root_world.x, -root_world.y);
        renderer.push_vnode(backdrop, "DropdownMenuBackdrop");
        let panel_guard = panel_world;
        let trigger_guard = trigger_rect;
        renderer.register_handler(
            "pointerdown",
            Arc::new(move |event: Event| {
                if let Event::PointerDown { x, y, .. } = event
                    && !panel_guard.contains(x, y)
                    && !trigger_guard.contains(x, y)
                {
                    cvkg_core::update_system_state(move |s| {
                        let mut s = s.clone();
                        s.set_component_state(DROPDOWN_OPEN_HASH, false);
                        s
                    });
                }
            }),
        );
        renderer.pop_vnode();

        // Panel background
        if crate::theme::glassmorphism_enabled() {
            renderer.bifrost(panel_rect, 12.0, 1.2, 0.9);
        }
        renderer.fill_rounded_rect(
            panel_rect,
            RADIUS_MD,
            theme::with_alpha(theme::surface_elevated(), 0.95),
        );
        renderer.stroke_rounded_rect(
            panel_rect,
            RADIUS_MD,
            theme::with_alpha(theme::accent(), 0.3),
            1.0,
        );

        // System-state hash for hovered item index
        let hover_hash = {
            use std::hash::{Hash, Hasher};
            let mut s = std::collections::hash_map::DefaultHasher::new();
            "dropdown_hover_idx".hash(&mut s);
            s.finish()
        };

        // Render items
        let mut current_y = panel_rect.y + 8.0;
        for (idx, item) in self.items.iter().enumerate() {
            if item.is_divider {
                // Divider line
                let divider_y = current_y + divider_height / 2.0;
                renderer.draw_line(
                    panel_rect.x + 8.0,
                    divider_y,
                    panel_rect.x + panel_rect.width - 8.0,
                    divider_y,
                    theme::menu_divider(),
                    1.0,
                );
                current_y += divider_height;
                continue;
            }

            let item_rect = Rect {
                x: panel_rect.x + 4.0,
                y: current_y,
                width: panel_rect.width - 8.0,
                height: item_height,
            };
            let item_world = item_rect.offset(panel_world.x, panel_world.y);

            // Read hover state
            let hovered: bool = cvkg_core::load_system_state()
                .get_component_state::<usize>(hover_hash)
                .and_then(|v| v.read().ok().map(|v| *v))
                .map(|h| h == idx)
                .unwrap_or(false);

            let selected = self
                .menu_state
                .as_ref()
                .and_then(|s| {
                    s.lock()
                        .ok()
                        .and_then(|state| state.selected_index())
                        .map(|sel| sel == idx)
                })
                .unwrap_or(false);

            // Hover / keyboard-selection background
            if hovered || selected {
                renderer.fill_rounded_rect(
                    item_rect,
                    RADIUS_SM,
                    theme::with_alpha(theme::primary(), 0.15),
                );
            }

            let mut text_x = item_rect.x + 8.0;

            // Icon
            if let Some(ref icon) = item.icon {
                renderer.draw_text_raw(icon, text_x, item_rect.y + 8.0, 12.0, theme::text_muted());
                text_x += 20.0;
            }

            // Label
            renderer.draw_text_raw(
                &item.label,
                text_x,
                item_rect.y + 8.0,
                FONT_BASE,
                theme::text(),
            );

            // Shortcut text (right-aligned)
            if let Some(ref shortcut) = item.shortcut {
                renderer.draw_text_raw(
                    shortcut,
                    item_rect.x + item_rect.width - 50.0,
                    item_rect.y + 8.0,
                    12.0,
                    theme::text_muted(),
                );
            }

            // Hover detection
            let item_rect_capture = item_world;
            let item_idx = idx;
            renderer.register_handler(
                "pointermove",
                Arc::new(move |event| {
                    if let Event::PointerMove { x, y, .. } = event
                        && item_rect_capture.contains(x, y)
                    {
                        cvkg_core::update_system_state(move |s| {
                            let mut s = s.clone();
                            s.set_component_state(hover_hash, item_idx);
                            s
                        });
                    }
                }),
            );

            // Click handler: fires on_click and closes dropdown
            let on_click = item.on_click.clone();
            let item_rect_click = item_world;
            renderer.register_handler(
                "pointerdown",
                Arc::new(move |event| {
                    if let Event::PointerDown { x, y, .. } = event
                        && item_rect_click.contains(x, y)
                    {
                        (on_click)();
                        cvkg_core::update_system_state(move |s| {
                            let mut s = s.clone();
                            s.set_component_state(DROPDOWN_OPEN_HASH, false);
                            s
                        });
                    }
                }),
            );

            current_y += item_height;
        }

        // Keyboard navigation driven by the shared MenuState controller.
        if let Some(state) = self.menu_state.clone() {
            let callbacks: Vec<Option<Arc<dyn Fn() + Send + Sync>>> = self
                .items
                .iter()
                .map(|i| {
                    if i.is_divider {
                        None
                    } else {
                        Some(i.on_click.clone())
                    }
                })
                .collect();
            renderer.register_handler(
                "keydown",
                Arc::new(move |event| {
                    if let Event::KeyDown { key, .. } = event {
                        let action = match Self::menu_key(&key) {
                            Some(mk) => state.lock().ok().and_then(|mut s| s.on_key(mk)),
                            None => {
                                if key.chars().count() == 1
                                    && let (Ok(mut s), Some(ch)) =
                                        (state.lock(), key.chars().next())
                                {
                                    s.typeahead(ch);
                                }
                                None
                            }
                        };
                        match action {
                            Some(MenuAction::Activate(id)) => {
                                let idx = state
                                    .lock()
                                    .ok()
                                    .and_then(|s| s.items().iter().position(|i| i.id == id));
                                if let Some(cb) =
                                    idx.and_then(|i| callbacks.get(i)).and_then(|c| c.as_ref())
                                {
                                    cb();
                                }
                            }
                            Some(MenuAction::Dismiss) => {
                                cvkg_core::update_system_state(|s| {
                                    let mut s = s.clone();
                                    s.set_component_state(DROPDOWN_OPEN_HASH, false);
                                    s
                                });
                            }
                            None => {}
                        }
                    }
                }),
            );
        }

        renderer.pop_vnode(); // DropdownMenuPanel
        renderer.pop_vnode(); // DropdownMenu
    }
    fn aria_properties(&self) -> Option<cvkg_core::AriaProperties> {
        Some(
            cvkg_core::AriaProperties::new(cvkg_core::AriaRole::Menu, "Dropdown menu")
                .expanded(self.is_open),
        )
    }

    fn on_key_event(&self, key: &str, _modifiers: KeyModifiers) -> bool {
        if let Some(state) = &self.menu_state
            && let Some(mk) = Self::menu_key(key)
            && let Ok(mut s) = state.lock()
        {
            return s.on_key(mk).is_some() || self.is_open;
        }
        match key {
            "Escape" => self.is_open,
            "Enter" | " " => match self.items.iter().find(|item| !item.is_divider) {
                Some(item) => {
                    (item.on_click)();
                    true
                }
                None => false,
            },
            _ => false,
        }
    }
}
