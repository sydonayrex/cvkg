use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

// =============================================================================
// FOCUS MANAGEMENT
// =============================================================================

/// Unique ID for a focusable element.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct FocusableId(String);

impl FocusableId {
    /// Returns the inner string representation of the focusable ID.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<&str> for FocusableId {
    fn from(s: &str) -> Self {
        Self(s.to_string())
    }
}
impl From<String> for FocusableId {
    fn from(s: String) -> Self {
        Self(s)
    }
}

/// Focus trap for confining Tab navigation (e.g., modals).
#[derive(Debug, Clone)]
pub struct FocusTrap {
    pub id: FocusableId,
    pub order: Vec<FocusableId>,
    pub wrap: bool,
}

impl FocusTrap {
    pub fn new(id: impl Into<FocusableId>, order: Vec<FocusableId>) -> Self {
        Self {
            id: id.into(),
            order,
            wrap: true,
        }
    }
}

/// Manages focus order, Tab/Shift+Tab navigation, and focus traps.
#[derive(Debug, Clone, Default)]
pub struct FocusManager {
    order: Vec<FocusableId>,
    order_set: HashSet<FocusableId>,
    focused: Option<FocusableId>,
    traps: Vec<FocusTrap>,
}

impl FocusManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(&mut self, id: impl Into<FocusableId>) {
        let id = id.into();
        if self.order_set.insert(id.clone()) {
            self.order.push(id);
        }
    }

    pub fn unregister(&mut self, id: &FocusableId) {
        if self.order_set.remove(id) {
            self.order.retain(|x| x != id);
        }
        if self.focused.as_ref() == Some(id) {
            self.focused = None;
        }
    }

    pub fn focused(&self) -> Option<&FocusableId> {
        self.focused.as_ref()
    }

    pub fn focus(&mut self, id: impl Into<FocusableId>) -> bool {
        let id = id.into();
        if self.order.contains(&id) || self.traps.iter().any(|t| t.order.contains(&id)) {
            self.focused = Some(id);
            true
        } else {
            false
        }
    }

    pub fn focus_next(&mut self) -> Option<&FocusableId> {
        let order = self.effective_order();
        if order.is_empty() {
            return None;
        }
        let idx = self
            .focused
            .as_ref()
            .and_then(|f| order.iter().position(|x| x == f));
        let next = match idx {
            Some(i) if i + 1 < order.len() => &order[i + 1],
            _ => &order[0],
        };
        self.focused = Some(next.clone());
        self.focused.as_ref()
    }

    pub fn focus_prev(&mut self) -> Option<&FocusableId> {
        let order = self.effective_order();
        if order.is_empty() {
            return None;
        }
        let idx = self
            .focused
            .as_ref()
            .and_then(|f| order.iter().position(|x| x == f));
        let prev = match idx {
            Some(i) if i > 0 => &order[i - 1],
            _ => &order[order.len() - 1],
        };
        self.focused = Some(prev.clone());
        self.focused.as_ref()
    }

    pub fn push_trap(&mut self, trap: FocusTrap) -> FocusableId {
        let id = trap.id.clone();
        self.traps.push(trap);
        id
    }

    pub fn pop_trap(&mut self) {
        self.traps.pop();
    }
    pub fn trap_count(&self) -> usize {
        self.traps.len()
    }

    /// Capture the current focus state as a restorable cookie.
    ///
    /// Use before opening a popup/modal; call [`FocusManager::restore_focus`]
    /// when it closes. The cookie is inert data — it stays valid even if
    /// elements are unregistered in the meantime (restore then fails
    /// gracefully instead of panicking).
    pub fn save_focus(&self) -> FocusCookie {
        FocusCookie {
            focused: self.focused.clone(),
        }
    }

    /// Restore focus from a [`FocusCookie`] captured with [`FocusManager::save_focus`].
    ///
    /// Returns `true` when the saved element is still focusable and focus was
    /// restored; `false` when it was unregistered (focus is left unchanged
    /// rather than forcing focus onto a dead element).
    pub fn restore_focus(&mut self, cookie: FocusCookie) -> bool {
        match cookie.focused {
            Some(id) => {
                let focusable =
                    self.order.contains(&id) || self.traps.iter().any(|t| t.order.contains(&id));
                if focusable {
                    self.focused = Some(id);
                    true
                } else {
                    false
                }
            }
            None => {
                self.focused = None;
                true
            }
        }
    }

    fn effective_order(&self) -> &[FocusableId] {
        self.traps
            .last()
            .map(|t| t.order.as_slice())
            .unwrap_or(&self.order)
    }
}

/// Opaque, serializable snapshot of focus state for save/restore.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FocusCookie {
    focused: Option<FocusableId>,
}

static NEXT_FOCUS_ID: AtomicU64 = AtomicU64::new(1);

/// Stable identity for a focusable widget. Clones share one id.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FocusHandle {
    id: Arc<u64>,
}

impl FocusHandle {
    pub fn new() -> Self {
        let id = NEXT_FOCUS_ID.fetch_add(1, Ordering::Relaxed);
        Self { id: Arc::new(id) }
    }

    pub fn id(&self) -> u64 {
        *self.id
    }
}

impl Default for FocusHandle {
    fn default() -> Self {
        Self::new()
    }
}

/// Active key contexts. The last pushed context wins during action lookup.
#[derive(Clone, Debug, Default)]
pub struct KeyContextStack {
    pub(crate) stack: Vec<&'static str>,
}

impl KeyContextStack {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push(&mut self, context: &'static str) {
        self.stack.push(context);
    }

    pub fn pop(&mut self) -> Option<&'static str> {
        self.stack.pop()
    }

    pub fn current(&self) -> Option<&'static str> {
        self.stack.last().copied()
    }

    pub fn is_empty(&self) -> bool {
        self.stack.is_empty()
    }
}
