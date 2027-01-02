use crate::theme;
use cvkg_core::load_system_state;
use cvkg_core::update_system_state;
use cvkg_core::{
    Event, Never, Rect, Renderer, Size, View,
    layout::{LayoutCache, LayoutView, SizeProposal},
};
use std::sync::Arc;

// System-state hash keys for the command palette
/// System-state key for the command palette's modal-open flag.
///
/// Exported so modal-aware components (such as `TextEditor`) can suppress
/// keyboard input while the palette owns focus.
pub const SPOTLIGHT_OPEN_HASH: u64 = 0xD00_0001;
const SPOTLIGHT_SELECTED_HASH: u64 = 0xD00_0002;
const SPOTLIGHT_SEARCH_HASH: u64 = 0xD00_0003;

/// A command palette for searching and executing commands.
#[doc(alias = "CommandPalette")]
#[derive(Clone)]
pub struct MimirSpotlight {
    /// The full list of registered commands (never modified at render time).
    pub(crate) all_commands: Vec<PaletteCommand>,
    /// The search text used for runtime filtering.
    pub(crate) search_text: String,
    /// Pre-selected index (used when opening via builder API).
    pub(crate) selected_index: usize,
    /// Pre-set open state (used when opening via builder API).
    pub(crate) is_open: bool,
}

#[derive(Clone)]
pub struct PaletteCommand {
    pub label: String,
    pub shortcut: Option<String>,
    pub action: Arc<dyn Fn() + Send + Sync>,
}

/// Fuzzy-match a command label against a query string.
/// Returns a score (higher = better match). A score of 0 means no match.
fn fuzzy_match(label: &str, query: &str) -> u32 {
    if query.is_empty() {
        return 1;
    }
    let label_lower = label.to_lowercase();
    let query_lower = query.to_lowercase();

    // Simple substring match first -- always works and is predictable.
    if label_lower.contains(&query_lower) {
        // Bonus for matching at start
        if label_lower.starts_with(&query_lower) {
            return 100;
        }
        // Check word-boundary match (e.g. "save" matches "Save File")
        for word in label_lower.split(|c: char| !c.is_alphanumeric()) {
            if word.starts_with(&query_lower) {
                return 80;
            }
        }
        return 50;
    }

    // Character-by-character fuzzy match (order-preserved subsequence).
    let mut qi: usize = 0;
    let query_chars: Vec<char> = query_lower.chars().collect();
    for ch in label_lower.chars() {
        if qi < query_chars.len() && ch == query_chars[qi] {
            qi += 1;
        }
    }
    if qi == query_chars.len() {
        // All characters found in order -- scored lower than substring
        return 25;
    }
    0
}

impl MimirSpotlight {
    /// Creates a new MimirSpotlight instance.
    pub fn new() -> Self {
        Self {
            all_commands: Vec::new(),
            search_text: String::new(),
            selected_index: 0,
            is_open: false,
        }
    }

    pub fn command<F>(mut self, label: &str, shortcut: Option<&str>, action: F) -> Self
    where
        F: Fn() + Send + Sync + 'static,
    {
        self.all_commands.push(PaletteCommand {
            label: label.to_string(),
            shortcut: shortcut.map(|s| s.to_string()),
            action: Arc::new(action),
        });
        self
    }

    /// Set the search text for runtime filtering.
    /// Unlike the previous build-time filtering, this stores the query and
    /// the filtering happens during `render()`.
    pub fn search(mut self, text: &str) -> Self {
        self.search_text = text.to_lowercase();
        self.selected_index = 0;
        self
    }

    /// Open the palette via the builder API.
    pub fn open(mut self) -> Self {
        self.is_open = true;
        self
    }

    /// Close the palette via the builder API.
    pub fn close(mut self) -> Self {
        self.is_open = false;
        self
    }

    /// Pre-select a command index via the builder API.
    pub fn select(mut self, index: usize) -> Self {
        self.selected_index = index.min(self.all_commands.len().saturating_sub(1));
        self
    }

    /// All registered commands, in declaration order.
    pub fn all_commands(&self) -> &[PaletteCommand] {
        &self.all_commands
    }

    /// Build a ⌘K command palette preloaded with real IDE and agent actions.
    ///
    /// `on_action` receives a stable command id whenever a command is
    /// activated by keyboard or pointer. Command labels carry their shortcut
    /// hints so the host can bind the same ids to real backend operations.
    pub fn ide_commands<F>(on_action: F) -> Self
    where
        F: Fn(&'static str) + Send + Sync + 'static,
    {
        let cb = Arc::new(on_action);
        let commands: &[(&'static str, &'static str, Option<&'static str>)] = &[
            ("new-file", "New File", Some("⌘N")),
            ("open-file", "Open File...", Some("⌘O")),
            ("save-file", "Save File", Some("⌘S")),
            ("find-in-files", "Find in Files", Some("⇧⌘F")),
            ("toggle-terminal", "Toggle Terminal", Some("⌃`")),
            ("toggle-sidebar", "Toggle Sidebar", Some("⌘B")),
            ("run-agent", "Run Agent", Some("⌘↵")),
            ("clear-agent", "Clear Agent Thread", None),
        ];
        let mut palette = Self::new();
        for &(id, label, shortcut) in commands {
            let cb = cb.clone();
            palette = palette.command(label, shortcut, move || cb(id));
        }
        palette
    }

    /// Handle a ⌘K / Ctrl+K toggle, returning `true` when it toggled the palette.
    pub fn handle_shortcut(key: &str, modifiers: cvkg_core::KeyModifiers) -> bool {
        if key.eq_ignore_ascii_case("k") && (modifiers.meta || modifiers.ctrl) {
            update_system_state(|s| {
                let mut s = s.clone();
                let current: bool = s
                    .get_component_state::<bool>(SPOTLIGHT_OPEN_HASH)
                    .and_then(|v| v.read().ok().map(|g| *g))
                    .unwrap_or(false);
                s.set_component_state(SPOTLIGHT_OPEN_HASH, !current);
                s
            });
            return true;
        }
        false
    }

    /// Returns the filtered commands based on the given search text.
    fn filtered_commands(&self, search_text: &str) -> Vec<&PaletteCommand> {
        if search_text.is_empty() {
            return self.all_commands.iter().collect();
        }
        let mut matched: Vec<(&PaletteCommand, u32)> = self
            .all_commands
            .iter()
            .filter_map(|cmd| {
                let score = fuzzy_match(&cmd.label, search_text);
                if score > 0 { Some((cmd, score)) } else { None }
            })
            .collect();
        matched.sort_by_key(|(_, score)| std::cmp::Reverse(*score));
        matched.into_iter().map(|(cmd, _)| cmd).collect()
    }
}

impl Default for MimirSpotlight {
    fn default() -> Self {
        Self::new()
    }
}

impl View for MimirSpotlight {
    type Body = Never;

    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn layout(&self) -> Option<&dyn cvkg_core::layout::LayoutView> {
        Some(self)
    }

    fn intrinsic_size(
        &self,
        _renderer: &mut dyn Renderer,
        proposal: cvkg_core::layout::SizeProposal,
    ) -> cvkg_core::Size {
        let height = self.all_commands.len() as f32 * 36.0;
        cvkg_core::Size {
            width: proposal.width.unwrap_or(480.0),
            height: height + 64.0,
        }
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "MimirSpotlight");
        renderer.set_key("mimir_spotlight");
        let world_offset = renderer.current_translation();

        // ── Sync builder-API state into system state on first render ──
        // Rule: .open() only seeds initial state on first render.
        // After that, system state owns the open/close flag — interaction
        // (clicking a command or the backdrop) can close it without the
        // builder fighting to reopen it every frame.
        {
            let state = load_system_state();

            if state
                .get_component_state::<bool>(SPOTLIGHT_OPEN_HASH)
                .is_none()
            {
                // First render: seed all state from builder values.
                update_system_state(|s| {
                    let mut s = s.clone();
                    s.set_component_state(SPOTLIGHT_OPEN_HASH, self.is_open);
                    s.set_component_state(SPOTLIGHT_SELECTED_HASH, self.selected_index as u64);
                    s.set_component_state(SPOTLIGHT_SEARCH_HASH, self.search_text.clone());
                    s
                });
            }

            let effective_open = state
                .get_component_state::<bool>(SPOTLIGHT_OPEN_HASH)
                .and_then(|v| v.read().ok().map(|g| *g))
                .unwrap_or(self.is_open);

            if !effective_open {
                renderer.pop_vnode();
                return;
            }
        }

        // ── Read runtime state from system state ──
        let (selected_index, search_text) = {
            let state = load_system_state();
            let sel = state
                .get_component_state::<u64>(SPOTLIGHT_SELECTED_HASH)
                .and_then(|v| v.read().ok().map(|g| *g as usize))
                .unwrap_or(self.selected_index);
            let txt = state
                .get_component_state::<String>(SPOTLIGHT_SEARCH_HASH)
                .and_then(|v| v.read().ok().map(|g| g.clone()))
                .unwrap_or_else(|| self.search_text.clone());
            (sel, txt)
        };

        // ── Filter commands at render time based on search_text ──
        let filtered = self.filtered_commands(&search_text);
        let filtered_count = filtered.len();

        // Clamp selected index to filtered list
        let selected_index = if filtered_count == 0 {
            0
        } else {
            selected_index.min(filtered_count - 1)
        };

        // ── Register keyboard: navigation + typing + execute/close (single handler) ──
        let selected_action = filtered.get(selected_index).map(|cmd| cmd.action.clone());
        renderer.register_handler(
            "keydown",
            Arc::new(move |event| {
                if let Event::KeyDown { key, modifiers, .. } = event {
                    match key.as_str() {
                        "ArrowUp" => {
                            update_system_state(|s| {
                                let mut s = s.clone();
                                let current: u64 = s
                                    .get_component_state::<u64>(SPOTLIGHT_SELECTED_HASH)
                                    .and_then(|v| v.read().ok().map(|g| *g))
                                    .unwrap_or(0);
                                let next = if current == 0 {
                                    filtered_count.saturating_sub(1) as u64
                                } else {
                                    current - 1
                                };
                                s.set_component_state(SPOTLIGHT_SELECTED_HASH, next);
                                s
                            });
                        }
                        "ArrowDown" => {
                            update_system_state(|s| {
                                let mut s = s.clone();
                                let current: u64 = s
                                    .get_component_state::<u64>(SPOTLIGHT_SELECTED_HASH)
                                    .and_then(|v| v.read().ok().map(|g| *g))
                                    .unwrap_or(0);
                                let next = if filtered_count == 0 {
                                    0
                                } else {
                                    (current + 1) % filtered_count as u64
                                };
                                s.set_component_state(SPOTLIGHT_SELECTED_HASH, next);
                                s
                            });
                        }
                        "Escape" => {
                            update_system_state(|s| {
                                let mut s = s.clone();
                                s.set_component_state(SPOTLIGHT_OPEN_HASH, false);
                                s.set_component_state(SPOTLIGHT_SELECTED_HASH, 0u64);
                                s.set_component_state(SPOTLIGHT_SEARCH_HASH, String::new());
                                s
                            });
                        }
                        "Return" | "Enter" => {
                            let state = load_system_state();
                            let open = state
                                .get_component_state::<bool>(SPOTLIGHT_OPEN_HASH)
                                .and_then(|v| v.read().ok().map(|g| *g))
                                .unwrap_or(false);
                            if open {
                                if let Some(action) = &selected_action {
                                    (action)();
                                }
                                update_system_state(|s| {
                                    let mut s = s.clone();
                                    s.set_component_state(SPOTLIGHT_OPEN_HASH, false);
                                    s.set_component_state(SPOTLIGHT_SELECTED_HASH, 0u64);
                                    s.set_component_state(SPOTLIGHT_SEARCH_HASH, String::new());
                                    s
                                });
                            }
                        }
                        "Backspace" | "Back" => {
                            update_system_state(|s| {
                                let mut s = s.clone();
                                let mut q = s
                                    .get_component_state::<String>(SPOTLIGHT_SEARCH_HASH)
                                    .and_then(|v| v.read().ok().map(|g| g.clone()))
                                    .unwrap_or_default();
                                q.pop();
                                s.set_component_state(SPOTLIGHT_SEARCH_HASH, q);
                                s.set_component_state(SPOTLIGHT_SELECTED_HASH, 0u64);
                                s
                            });
                        }
                        "Space" => {
                            update_system_state(|s| {
                                let mut s = s.clone();
                                let mut q = s
                                    .get_component_state::<String>(SPOTLIGHT_SEARCH_HASH)
                                    .and_then(|v| v.read().ok().map(|g| g.clone()))
                                    .unwrap_or_default();
                                q.push(' ');
                                s.set_component_state(SPOTLIGHT_SEARCH_HASH, q);
                                s.set_component_state(SPOTLIGHT_SELECTED_HASH, 0u64);
                                s
                            });
                        }
                        _ => {
                            let has_cmd = modifiers.ctrl || modifiers.meta || modifiers.alt;
                            if !has_cmd && !key.is_empty() && !key.chars().any(|c| c.is_control()) {
                                let is_named_key = key.len() > 1
                                    && key.chars().all(|c| c.is_ascii_alphabetic() || c == '_');
                                if !is_named_key {
                                    let key = key.clone();
                                    update_system_state(|s| {
                                        let mut s = s.clone();
                                        let mut q = s
                                            .get_component_state::<String>(SPOTLIGHT_SEARCH_HASH)
                                            .and_then(|v| v.read().ok().map(|g| g.clone()))
                                            .unwrap_or_default();
                                        q.push_str(&key);
                                        s.set_component_state(SPOTLIGHT_SEARCH_HASH, q);
                                        s.set_component_state(SPOTLIGHT_SELECTED_HASH, 0u64);
                                        s
                                    });
                                }
                            }
                        }
                    }
                }
            }),
        );

        // ── Calculate palette dimensions ──
        let palette_width = 480.0_f32.min((rect.width - 24.0).max(120.0));
        let item_height = crate::theme::density_scale(36.0);
        let top_padding = 56.0_f32;
        let palette_height =
            (filtered_count as f32 * item_height + top_padding + 8.0).min(rect.height);
        let palette_x = rect.x + (rect.width - palette_width) / 2.0;
        let palette_y = rect.y + (rect.height - palette_height) / 2.0;

        let palette_rect = Rect {
            x: palette_x,
            y: palette_y,
            width: palette_width,
            height: palette_height,
        };

        // ── Capture geometry for the single root-level handler ──
        let start_y = palette_rect.y + top_padding;
        let item_rects: Vec<Rect> = (0..filtered_count)
            .map(|i| Rect {
                x: palette_rect.x + 12.0,
                y: start_y + i as f32 * item_height,
                width: palette_width - 24.0,
                height: item_height,
            })
            .collect();

        // Clone actions for the handler
        let actions: Vec<Arc<dyn Fn() + Send + Sync>> =
            filtered.iter().map(|cmd| cmd.action.clone()).collect();

        // ── Paste into search query ──
        renderer.register_handler(
            "paste",
            Arc::new(move |event| {
                if let Event::Paste(ref text) = event {
                    if text.is_empty() {
                        return;
                    }
                    let paste = text.clone();
                    update_system_state(|s| {
                        let mut s = s.clone();
                        let mut q = s
                            .get_component_state::<String>(SPOTLIGHT_SEARCH_HASH)
                            .and_then(|v| v.read().ok().map(|g| g.clone()))
                            .unwrap_or_default();
                        q.push_str(&paste);
                        s.set_component_state(SPOTLIGHT_SEARCH_HASH, q);
                        s.set_component_state(SPOTLIGHT_SELECTED_HASH, 0u64);
                        s
                    });
                }
            }),
        );

        // ── IME commit into search query ──
        renderer.register_handler(
            "ime",
            Arc::new(move |event| {
                if let Event::Ime(ref text) = event {
                    if text.is_empty() {
                        return;
                    }
                    let ime = text.clone();
                    update_system_state(|s| {
                        let mut s = s.clone();
                        let mut q = s
                            .get_component_state::<String>(SPOTLIGHT_SEARCH_HASH)
                            .and_then(|v| v.read().ok().map(|g| g.clone()))
                            .unwrap_or_default();
                        q.push_str(&ime);
                        s.set_component_state(SPOTLIGHT_SEARCH_HASH, q);
                        s.set_component_state(SPOTLIGHT_SELECTED_HASH, 0u64);
                        s
                    });
                }
            }),
        );

        // ── Single pointerdown handler on the root MimirSpotlight VNode ──
        // Borrowing the DropdownMenu pattern: pointerdown fires immediately on press,
        // no capture/release cycle. Hit-testing is done by coordinate math here.
        let pr = palette_rect.offset(world_offset.x, world_offset.y);
        let irs: Vec<Rect> = item_rects
            .iter()
            .map(|r| r.offset(world_offset.x, world_offset.y))
            .collect();
        renderer.register_handler(
            "pointerdown",
            Arc::new(move |event| {
                if let Event::PointerDown { x, y, .. } = event {
                    // Click outside palette panel → close
                    if !pr.contains(x, y) {
                        update_system_state(|s| {
                            let mut s = s.clone();
                            s.set_component_state(SPOTLIGHT_OPEN_HASH, false);
                            s.set_component_state(SPOTLIGHT_SELECTED_HASH, 0u64);
                            s.set_component_state(SPOTLIGHT_SEARCH_HASH, String::new());
                            s
                        });
                        return;
                    }
                    // Click inside an item → execute
                    for (i, item_rect) in irs.iter().enumerate() {
                        if item_rect.contains(x, y) {
                            update_system_state(|s| {
                                let mut s = s.clone();
                                s.set_component_state(SPOTLIGHT_SELECTED_HASH, i as u64);
                                s
                            });
                            if let Some(action) = actions.get(i) {
                                (action)();
                            }
                            update_system_state(|s| {
                                let mut s = s.clone();
                                s.set_component_state(SPOTLIGHT_OPEN_HASH, false);
                                s.set_component_state(SPOTLIGHT_SELECTED_HASH, 0u64);
                                s.set_component_state(SPOTLIGHT_SEARCH_HASH, String::new());
                                s
                            });
                            return;
                        }
                    }
                }
            }),
        );

        // ── Render backdrop ──
        renderer.fill_rect(rect, [0.02, 0.02, 0.04, 0.6]);

        // ── Render palette panel ──
        renderer.fill_rounded_rect(palette_rect, 8.0, [0.05, 0.05, 0.07, 1.0]);
        renderer.stroke_rounded_rect(palette_rect, 8.0, [0.25, 0.25, 0.28, 1.0], 1.5);

        // ── Render search input ──
        let search_rect = Rect {
            x: palette_rect.x + 12.0,
            y: palette_rect.y + 8.0,
            width: palette_width - 24.0,
            height: 36.0,
        };
        renderer.fill_rounded_rect(search_rect, 6.0, [0.06, 0.06, 0.08, 1.0]);

        let outline_rect = Rect {
            x: search_rect.x - 2.0,
            y: search_rect.y - 2.0,
            width: search_rect.width + 4.0,
            height: search_rect.height + 4.0,
        };
        renderer.stroke_rounded_rect(outline_rect, 6.0, theme::accent(), 2.0);

        renderer.draw_text_raw(
            &format!("> {}", search_text),
            search_rect.x + 8.0,
            search_rect.y + 12.0,
            14.0,
            [1.0, 1.0, 1.0, 1.0],
        );

        // ── Render commands ──
        for (i, cmd) in filtered.iter().enumerate() {
            let cmd_rect = item_rects[i];

            let is_selected = i == selected_index;
            let bg = if is_selected {
                [0.2, 0.2, 0.25, 1.0]
            } else {
                [0.0, 0.0, 0.0, 0.0]
            };
            if is_selected {
                renderer.fill_rounded_rect(cmd_rect, 4.0, bg);
                renderer.stroke_rounded_rect(cmd_rect, 4.0, theme::accent(), 1.0);
            }

            let text_color = if is_selected {
                [1.0, 1.0, 1.0, 1.0]
            } else {
                [0.7, 0.7, 0.7, 1.0]
            };
            renderer.draw_text_raw(
                &cmd.label,
                cmd_rect.x + 8.0,
                cmd_rect.y + 12.0,
                13.0,
                text_color,
            );

            if let Some(ref shortcut) = cmd.shortcut {
                let shortcut_x = cmd_rect.x + cmd_rect.width - 80.0;
                renderer.draw_text_raw(
                    shortcut,
                    shortcut_x,
                    cmd_rect.y + 12.0,
                    11.0,
                    theme::text_muted(),
                );
            }
        }
        renderer.pop_vnode();
    }
    fn aria_properties(&self) -> Option<cvkg_core::AriaProperties> {
        Some(
            cvkg_core::AriaProperties::new(cvkg_core::AriaRole::Dialog, "Command palette")
                .expanded(self.is_open),
        )
    }
}

impl LayoutView for MimirSpotlight {
    fn size_that_fits(
        &self,
        _proposal: SizeProposal,
        _subviews: &[&dyn LayoutView],
        _cache: &mut LayoutCache,
    ) -> Size {
        let height = (self.all_commands.len() as f32 * 36.0).max(100.0);
        Size {
            width: 480.0,
            height: height + 56.0,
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

/// Launcher provides a quick search and launch interface, representing the bridge between worlds.
pub struct Launcher {
    pub(crate) items: Vec<QuickItem>,
    pub(crate) search: String,
}

pub struct QuickItem {
    pub label: String,
    pub icon: String,
    pub action: Arc<dyn Fn() + Send + Sync>,
}

impl Launcher {
    /// Creates a new BifrostLauncher instance.
    pub fn new() -> Self {
        Self {
            items: Vec::new(),
            search: String::new(),
        }
    }

    pub fn item<F>(mut self, label: &str, icon: &str, action: F) -> Self
    where
        F: Fn() + Send + Sync + 'static,
    {
        self.items.push(QuickItem {
            label: label.to_string(),
            icon: icon.to_string(),
            action: Arc::new(action),
        });
        self
    }

    pub fn search(mut self, text: &str) -> Self {
        self.search = text.to_lowercase();
        self
    }
}

impl Default for Launcher {
    fn default() -> Self {
        Self::new()
    }
}

impl View for Launcher {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "BifrostLauncher");
        let filtered: Vec<_> = self
            .items
            .iter()
            .filter(|item| item.label.to_lowercase().contains(&self.search))
            .collect();

        if filtered.is_empty() {
            renderer.draw_text_raw(
                "No results",
                rect.x + 12.0,
                rect.y + 12.0,
                14.0,
                theme::text_muted(),
            );
            renderer.pop_vnode();
            return;
        }

        let item_height = crate::theme::density_scale(40.0);
        for (i, item) in filtered.iter().enumerate() {
            let item_rect = Rect {
                x: rect.x + 8.0,
                y: rect.y + i as f32 * item_height,
                width: rect.width - 16.0,
                height: item_height,
            };

            renderer.fill_rounded_rect(item_rect, 4.0, theme::input_bg());
            renderer.draw_text_raw(
                &item.icon,
                item_rect.x + 8.0,
                item_rect.y + 12.0,
                16.0,
                theme::info(),
            );
            renderer.draw_text_raw(
                &item.label,
                item_rect.x + 32.0,
                item_rect.y + 14.0,
                13.0,
                theme::text(),
            );
        }
        renderer.pop_vnode();
    }
}

impl LayoutView for Launcher {
    fn size_that_fits(
        &self,
        _proposal: SizeProposal,
        _subviews: &[&dyn LayoutView],
        _cache: &mut LayoutCache,
    ) -> Size {
        let filtered_count = self
            .items
            .iter()
            .filter(|item| item.label.to_lowercase().contains(&self.search))
            .count();
        Size {
            width: 300.0,
            height: (filtered_count as f32 * 40.0).max(60.0),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_palette_filters_by_search_text() {
        let p = MimirSpotlight::new()
            .command("Open File", Some("Cmd+O"), || {})
            .command("Run Agent", None, || {});
        let filtered = p.filtered_commands("run");
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].label, "Run Agent");
    }

    #[test]
    fn command_palette_empty_search_returns_all() {
        let p = MimirSpotlight::new()
            .command("Open File", None, || {})
            .command("Run Agent", None, || {});
        let filtered = p.filtered_commands("");
        assert_eq!(filtered.len(), 2);
    }
}
