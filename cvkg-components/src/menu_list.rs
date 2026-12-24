/// A menu action emitted by [`MenuState`] in response to keyboard input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MenuAction {
    /// The currently selected item was activated (e.g. Enter).
    Activate(String),
    /// The menu was dismissed (e.g. Escape).
    Dismiss,
}

/// Keyboard keys handled by [`MenuState`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuKey {
    Up,
    Down,
    Enter,
    Escape,
}

/// A single menu item.
///
/// Items are identified by a stable `id` and displayed with `label`.
/// Disabled items are skipped by keyboard navigation and type-ahead.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuItem {
    pub id: String,
    pub label: String,
    pub enabled: bool,
}

impl MenuItem {
    /// Creates an enabled action item.
    pub fn action(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            enabled: true,
        }
    }

    /// Returns a disabled copy of this item.
    pub fn disabled(mut self) -> Self {
        self.enabled = false;
        self
    }
}

/// A named section of menu items (minimal container for grouping).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MenuSection {
    pub label: String,
    pub items: Vec<MenuItem>,
}

impl MenuSection {
    pub fn new(label: impl Into<String>, items: Vec<MenuItem>) -> Self {
        Self {
            label: label.into(),
            items,
        }
    }
}

/// A menu composed of sections (minimal container).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MenuList {
    pub sections: Vec<MenuSection>,
}

impl MenuList {
    pub fn new(sections: Vec<MenuSection>) -> Self {
        Self { sections }
    }

    /// Flattens all section items into a single list (preserving order).
    pub fn items(&self) -> Vec<MenuItem> {
        self.sections
            .iter()
            .flat_map(|s| s.items.iter().cloned())
            .collect()
    }
}

/// Keyboard-navigable selection state for a flat list of menu items.
///
/// Selection always points at an enabled item when one exists. Navigation
/// (Up/Down/type-ahead) wraps around the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuState {
    items: Vec<MenuItem>,
    selected: Option<usize>,
}

impl MenuState {
    /// Creates state from items, selecting the first enabled item if any.
    pub fn new(items: Vec<MenuItem>) -> Self {
        let selected = items.iter().position(|i| i.enabled);
        Self { items, selected }
    }

    /// Returns the selected item's id, if any.
    pub fn selected_id(&self) -> Option<&str> {
        self.selected
            .and_then(|i| self.items.get(i))
            .map(|i| i.id.as_str())
    }

    /// Returns the selected index, if any.
    pub fn selected_index(&self) -> Option<usize> {
        self.selected
    }

    /// Returns the items slice.
    pub fn items(&self) -> &[MenuItem] {
        &self.items
    }

    /// Moves selection to the next enabled item, wrapping around.
    pub fn move_next(&mut self) {
        self.move_by(1);
    }

    /// Moves selection to the previous enabled item, wrapping around.
    pub fn move_prev(&mut self) {
        self.move_by(-1);
    }

    fn move_by(&mut self, dir: i32) {
        let len = self.items.len();
        if len == 0 {
            self.selected = None;
            return;
        }
        let mut idx = match self.selected {
            Some(i) => i as i32,
            // Start one step before the first candidate so the first increment
            // lands on the first enabled item in the movement direction.
            None if dir >= 0 => -1,
            None => 0,
        };
        for _ in 0..len {
            idx = (idx + dir).rem_euclid(len as i32);
            let u = idx as usize;
            if self.items[u].enabled {
                self.selected = Some(u);
                return;
            }
        }
        // No enabled items; keep selection unset.
        self.selected = None;
    }

    /// Type-ahead: selects the next enabled item whose label or id starts with
    /// `ch` (case-insensitive). Search starts after the current selection and wraps.
    pub fn typeahead(&mut self, ch: char) {
        let needle = ch.to_lowercase().next();
        let Some(needle) = needle else {
            return;
        };
        let len = self.items.len();
        if len == 0 {
            return;
        }
        let start = match self.selected {
            Some(i) => (i + 1) % len,
            None => 0,
        };
        for offset in 0..len {
            let idx = (start + offset) % len;
            let item = &self.items[idx];
            if !item.enabled {
                continue;
            }
            if starts_with_char_ci(&item.label, needle) || starts_with_char_ci(&item.id, needle) {
                self.selected = Some(idx);
                return;
            }
        }
    }

    /// Handles a keyboard key, returning an action when one is produced.
    ///
    /// - Up/Down: move selection (no action emitted).
    /// - Enter: activates the selected item.
    /// - Escape: dismisses the menu.
    pub fn on_key(&mut self, key: MenuKey) -> Option<MenuAction> {
        match key {
            MenuKey::Up => {
                self.move_prev();
                None
            }
            MenuKey::Down => {
                self.move_next();
                None
            }
            MenuKey::Enter => self
                .selected
                .and_then(|i| self.items.get(i))
                .filter(|i| i.enabled)
                .map(|i| MenuAction::Activate(i.id.clone())),
            MenuKey::Escape => Some(MenuAction::Dismiss),
        }
    }
}

fn starts_with_char_ci(s: &str, needle_lower: char) -> bool {
    s.chars()
        .next()
        .and_then(|c| c.to_lowercase().next())
        .is_some_and(|c| c == needle_lower)
}

#[cfg(test)]
mod tests {
    use super::{MenuItem, MenuState};

    #[test]
    fn move_from_none_lands_on_first_enabled_in_direction() {
        // Construct a state with no current selection but with enabled items.
        let mut s = MenuState {
            items: vec![
                MenuItem::action("a", "A"),
                MenuItem::action("b", "B"),
                MenuItem::action("c", "C"),
            ],
            selected: None,
        };

        s.move_next();
        assert_eq!(s.selected_id(), Some("a"));

        // Reset to None and move up: should land on last enabled (first in up direction).
        s.selected = None;
        s.move_prev();
        assert_eq!(s.selected_id(), Some("c"));
    }

    #[test]
    fn move_from_none_skips_disabled_in_direction() {
        let mut s = MenuState {
            items: vec![
                MenuItem::action("a", "A").disabled(),
                MenuItem::action("b", "B"),
                MenuItem::action("c", "C").disabled(),
            ],
            selected: None,
        };

        s.move_next();
        assert_eq!(s.selected_id(), Some("b"));

        s.selected = None;
        s.move_prev();
        assert_eq!(s.selected_id(), Some("b"));
    }
}
