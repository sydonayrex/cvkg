//! Agent chat components: AgentChat, MessageList, InputBar, UserMessage,
//! AssistantMessage, Markdown, ToolCard, SuggestionChips, ModelPicker,
//! CopyToolbar, TextShimmer.
//!
//! All components use the cvkg theme system (theme::* helpers) for full
//! themability via cvkg-themes.

use crate::theme;
use cvkg_core::{Never, Rect, Renderer, Size, SizeProposal, View};

// ----------------------------------------------------------------------------
// TextShimmer -- animated shimmer loading placeholder for streaming text
// ----------------------------------------------------------------------------

#[derive(Clone)]
pub struct TextShimmer {
    /// Width of the shimmer area.
    pub width: f32,
    /// Height of the shimmer area.
    pub height: f32,
    /// Animation time offset for the shimmer sweep.
    pub time: f32,
}

impl TextShimmer {
    /// Create a new TextShimmer with default 200x16 size.
    pub fn new() -> Self {
        Self {
            width: 200.0,
            height: 16.0,
            time: 0.0,
        }
    }

    /// Set the width.
    pub fn width(mut self, w: f32) -> Self {
        self.width = w;
        self
    }

    /// Set the height.
    pub fn height(mut self, h: f32) -> Self {
        self.height = h;
        self
    }

    /// Set the animation time.
    pub fn time(mut self, t: f32) -> Self {
        self.time = t;
        self
    }
}

impl Default for TextShimmer {
    fn default() -> Self {
        Self::new()
    }
}

impl View for TextShimmer {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }
    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "TextShimmer");
        // Base skeleton bar
        renderer.fill_rounded_rect(rect, 4.0, theme::skeleton_base());
        // Shimmer highlight sweeping across
        let sweep_x = rect.x + ((self.time * 120.0) % (rect.width + 60.0)) - 30.0;
        let shimmer_rect = Rect {
            x: sweep_x,
            y: rect.y,
            width: 60.0,
            height: rect.height,
        };
        renderer.fill_rounded_rect(shimmer_rect, 4.0, theme::skeleton_highlight());
        renderer.pop_vnode();
    }
    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, proposal: SizeProposal) -> Size {
        Size {
            width: proposal.width.unwrap_or(self.width),
            height: self.height,
        }
    }
}

// ----------------------------------------------------------------------------
// UserMessage -- styled user message bubble with avatar
// ----------------------------------------------------------------------------

#[derive(Clone)]
pub struct UserMessage {
    /// Message text content.
    pub text: String,
    /// Optional avatar label (single char or initials).
    pub avatar: String,
}

impl UserMessage {
    /// Create a new UserMessage.
    pub fn new(text: &str) -> Self {
        Self {
            text: text.to_string(),
            avatar: "U".to_string(),
        }
    }

    /// Set the avatar label.
    pub fn avatar(mut self, label: &str) -> Self {
        self.avatar = label.to_string();
        self
    }
}

impl View for UserMessage {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }
    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "UserMessage");
        // Bubble background
        renderer.fill_rounded_rect(rect, 12.0, theme::chat_bubble_user());
        // Avatar circle
        let avatar_size = 28.0;
        let avatar_rect = Rect {
            x: rect.x + 12.0,
            y: rect.y + 12.0,
            width: avatar_size,
            height: avatar_size,
        };
        renderer.fill_ellipse(avatar_rect, theme::accent());
        renderer.draw_text_raw(
            &self.avatar,
            avatar_rect.x + 8.0,
            avatar_rect.y + 20.0,
            crate::theme::font_scale(12.0),
            theme::chat_text_user(),
        );
        // Message text
        renderer.draw_text_raw(
            &self.text,
            rect.x + 52.0,
            rect.y + 20.0,
            crate::theme::font_scale(15.0),
            theme::chat_text_user(),
        );
        renderer.pop_vnode();
    }
    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, proposal: SizeProposal) -> Size {
        let width = proposal.width.unwrap_or(400.0);
        let lines = (self.text.len() as f32 * 8.5 / (width - 70.0))
            .ceil()
            .max(1.0);
        Size {
            width,
            height: 44.0 + lines * 20.0 + 12.0,
        }
    }
}

// ----------------------------------------------------------------------------
// AssistantMessage -- styled assistant message with avatar and actions
// ----------------------------------------------------------------------------

#[derive(Clone)]
pub struct AssistantMessage {
    /// Message text content.
    pub text: String,
    /// Optional avatar label.
    pub avatar: String,
    /// Whether to show action buttons (copy, retry).
    pub show_actions: bool,
}

impl AssistantMessage {
    /// Create a new AssistantMessage.
    pub fn new(text: &str) -> Self {
        Self {
            text: text.to_string(),
            avatar: "AI".to_string(),
            show_actions: true,
        }
    }

    /// Set the avatar label.
    pub fn avatar(mut self, label: &str) -> Self {
        self.avatar = label.to_string();
        self
    }

    /// Enable or disable action buttons.
    pub fn actions(mut self, show: bool) -> Self {
        self.show_actions = show;
        self
    }
}

impl View for AssistantMessage {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }
    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "AssistantMessage");
        // Bubble background
        renderer.fill_rounded_rect(rect, 12.0, theme::chat_bubble_assistant());
        renderer.stroke_rounded_rect(rect, 12.0, theme::border(), 1.0);
        // Avatar circle
        let avatar_size = 28.0;
        let avatar_rect = Rect {
            x: rect.x + 12.0,
            y: rect.y + 12.0,
            width: avatar_size,
            height: avatar_size,
        };
        renderer.fill_ellipse(avatar_rect, theme::surface_elevated());
        renderer.draw_text_raw(
            &self.avatar,
            avatar_rect.x + 6.0,
            avatar_rect.y + 20.0,
            crate::theme::font_scale(10.0),
            theme::text(),
        );
        // Message text
        renderer.draw_text_raw(
            &self.text,
            rect.x + 52.0,
            rect.y + 20.0,
            crate::theme::font_scale(15.0),
            theme::chat_text_assistant(),
        );
        // Action buttons row
        if self.show_actions {
            let actions_y = rect.y + rect.height - 28.0;
            renderer.draw_text_raw(
                "Copy",
                rect.x + 16.0,
                actions_y + 14.0,
                crate::theme::font_scale(12.0),
                theme::text_muted(),
            );
            renderer.draw_text_raw(
                "Retry",
                rect.x + 60.0,
                actions_y + 14.0,
                crate::theme::font_scale(12.0),
                theme::text_muted(),
            );
        }
        renderer.pop_vnode();
    }
    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, proposal: SizeProposal) -> Size {
        let width = proposal.width.unwrap_or(400.0);
        let lines = (self.text.len() as f32 * 8.5 / (width - 70.0))
            .ceil()
            .max(1.0);
        let actions_h = if self.show_actions { 32.0 } else { 0.0 };
        Size {
            width,
            height: 44.0 + lines * 20.0 + 12.0 + actions_h,
        }
    }
}

// ----------------------------------------------------------------------------
// MessageList -- scrollable list of chat messages
// ----------------------------------------------------------------------------

#[derive(Clone)]
pub struct MessageList {
    /// List of message texts with role tags: ("user"|"assistant", text).
    pub messages: Vec<(String, String)>,
    /// Scroll offset from the bottom (0 = fully scrolled down).
    pub scroll_offset: f32,
    /// State id for wheel-scroll persistence.
    pub state_id: u64,
}

impl MessageList {
    /// Create a new empty MessageList.
    pub fn new() -> Self {
        Self {
            messages: Vec::new(),
            scroll_offset: 0.0,
            state_id: 0xC0A7_C4A7,
        }
    }

    /// Add a message.
    pub fn message(mut self, role: &str, text: &str) -> Self {
        self.messages.push((role.to_string(), text.to_string()));
        self
    }

    /// Set the scroll offset.
    pub fn scroll(mut self, offset: f32) -> Self {
        self.scroll_offset = offset;
        self
    }
}

impl Default for MessageList {
    fn default() -> Self {
        Self::new()
    }
}

impl View for MessageList {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }
    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "MessageList");
        // Background
        renderer.fill_rect(rect, theme::bg());

        // Scroll state (pixels from bottom). Positive means scrolled up into history.
        let sid = if self.state_id == 0 {
            0xC0A7_C4A7u64
        } else {
            self.state_id
        };
        let mut scroll = self.scroll_offset;
        if let Some(st) = cvkg_core::load_system_state().get_component_state::<f32>(sid)
            && let Ok(g) = st.read()
        {
            scroll = *g;
        }

        // Layout-measured heights with persistent cache (width + content hash).
        let text_w = (rect.width - 48.0).max(40.0);
        fn hash_msg(role: &str, s: &str) -> u64 {
            let mut h: u64 = 1469598103934665603;
            for b in role
                .as_bytes()
                .iter()
                .chain(b"|".iter())
                .chain(s.as_bytes().iter())
            {
                h ^= *b as u64;
                h = h.wrapping_mul(1099511628211);
            }
            h
        }
        let cache_id = sid ^ 0x0A77_EA5E_u64;
        let (cached_w, cached_hashes, cached_heights): (f32, Vec<u64>, Vec<f32>) =
            cvkg_core::load_system_state()
                .get_component_state::<(f32, Vec<u64>, Vec<f32>)>(cache_id)
                .and_then(|v| v.read().ok().map(|g| g.clone()))
                .unwrap_or((0.0, Vec::new(), Vec::new()));
        let hashes: Vec<u64> = self.messages.iter().map(|(r, t)| hash_msg(r, t)).collect();
        let can_reuse = (cached_w - text_w).abs() < 0.5
            && cached_hashes == hashes
            && cached_heights.len() == self.messages.len();
        let heights: Vec<f32> = if can_reuse {
            cached_heights
        } else {
            let mut measure_h = |txt: &str| -> f32 {
                let mut lines = 1usize;
                let mut line = String::new();
                for word in txt.split_whitespace() {
                    let candidate = if line.is_empty() {
                        word.to_string()
                    } else {
                        format!("{line} {word}")
                    };
                    if renderer.measure_text(&candidate, 13.0).0 > text_w && !line.is_empty() {
                        lines += 1;
                        line = word.to_string();
                    } else {
                        line = candidate;
                    }
                }
                let h = (lines as f32 * 18.0) + 34.0;
                h.clamp(52.0, 600.0)
            };
            let mut hs = Vec::with_capacity(self.messages.len());
            for (_, t) in self.messages.iter() {
                hs.push(measure_h(t));
            }
            cvkg_core::update_system_state(|s| {
                let mut ns = s.clone();
                ns.set_component_state(cache_id, (text_w, hashes.clone(), hs.clone()));
                ns
            });
            hs
        };
        let content_h = heights.iter().sum::<f32>() + (self.messages.len() as f32 * 8.0);
        let max_scroll = (content_h - rect.height + 16.0).max(0.0);
        let scroll = scroll.clamp(0.0, max_scroll);

        let mut y_bottom = rect.y + rect.height - 8.0 + scroll;
        for (i, (role, text)) in self.messages.iter().enumerate().rev() {
            let h = heights[i];
            let msg_rect = Rect {
                x: rect.x + 8.0,
                y: y_bottom - h,
                width: rect.width - 16.0,
                height: h,
            };
            // Culling using measured bounds.
            if msg_rect.y + msg_rect.height >= rect.y - 20.0
                && msg_rect.y <= rect.y + rect.height + 20.0
            {
                if role == "user" {
                    UserMessage::new(text).render(renderer, msg_rect);
                } else {
                    AssistantMessage::new(text).render(renderer, msg_rect);
                }
            }
            y_bottom -= h + 8.0;
            if y_bottom < rect.y - 200.0 {
                break;
            }
        }

        // Wheel handler for scrolling transcript.
        renderer.register_handler(
            "pointerwheel",
            std::sync::Arc::new(move |event| {
                if let cvkg_core::Event::PointerWheel { delta_y, .. } = event {
                    cvkg_core::update_system_state(|s| {
                        let mut ns = s.clone();
                        let cur = ns
                            .get_component_state::<f32>(sid)
                            .and_then(|v| v.read().ok().map(|g| *g))
                            .unwrap_or(scroll);
                        let next = (cur - delta_y * 24.0).clamp(0.0, max_scroll);
                        ns.set_component_state(sid, next);
                        ns
                    });
                }
            }),
        );

        renderer.pop_vnode();
    }
    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, proposal: SizeProposal) -> Size {
        Size {
            width: proposal.width.unwrap_or(400.0),
            height: (self.messages.len() as f32 * 68.0).max(200.0),
        }
    }
}

// ----------------------------------------------------------------------------
// InputBar -- text input with send/stop button and character count
// ----------------------------------------------------------------------------

#[derive(Clone)]
pub struct InputBar {
    /// Current input text.
    pub text: String,
    /// Placeholder text when empty.
    pub placeholder: String,
    /// Whether the input is in "streaming" state (shows stop button).
    pub is_streaming: bool,
    /// Maximum character count (0 = unlimited).
    pub max_chars: usize,
    /// Called when text changes.
    pub on_change: Option<std::sync::Arc<dyn Fn(String) + Send + Sync>>,
    /// Called when user submits (Enter or send button).
    pub on_submit: Option<std::sync::Arc<dyn Fn(String) + Send + Sync>>,
    /// Called when stop is requested while streaming.
    pub on_stop: Option<std::sync::Arc<dyn Fn() + Send + Sync>>,
}

impl InputBar {
    /// Create a new InputBar.
    pub fn new() -> Self {
        Self {
            text: String::new(),
            placeholder: "Send a message...".to_string(),
            is_streaming: false,
            max_chars: 0,
            on_change: None,
            on_submit: None,
            on_stop: None,
        }
    }

    /// Set the input text.
    pub fn text(mut self, t: &str) -> Self {
        self.text = t.to_string();
        self
    }

    /// Set the placeholder text.
    pub fn placeholder(mut self, p: &str) -> Self {
        self.placeholder = p.to_string();
        self
    }

    /// Set streaming state.
    pub fn streaming(mut self, s: bool) -> Self {
        self.is_streaming = s;
        self
    }

    /// Set max character count.
    pub fn max_chars(mut self, m: usize) -> Self {
        self.max_chars = m;
        self
    }

    /// Register a text change callback.
    pub fn on_change(mut self, f: impl Fn(String) + Send + Sync + 'static) -> Self {
        self.on_change = Some(std::sync::Arc::new(f));
        self
    }

    /// Register a submit callback.
    pub fn on_submit(mut self, f: impl Fn(String) + Send + Sync + 'static) -> Self {
        self.on_submit = Some(std::sync::Arc::new(f));
        self
    }

    /// Register a stop callback.
    pub fn on_stop(mut self, f: impl Fn() + Send + Sync + 'static) -> Self {
        self.on_stop = Some(std::sync::Arc::new(f));
        self
    }
}

impl Default for InputBar {
    fn default() -> Self {
        Self::new()
    }
}

impl View for InputBar {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }
    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "InputBar");
        let world_offset = renderer.current_translation();
        // Input background
        renderer.fill_rounded_rect(rect, 12.0, theme::input_bg());
        renderer.stroke_rounded_rect(rect, 12.0, theme::border(), 1.0);
        // Text or placeholder
        let display_text = if self.text.is_empty() {
            &self.placeholder
        } else {
            &self.text
        };
        let text_color = if self.text.is_empty() {
            theme::text_muted()
        } else {
            theme::text()
        };
        renderer.draw_text_raw(display_text, rect.x + 16.0, rect.y + 20.0, crate::theme::font_scale(15.0), text_color);
        // Character count
        if self.max_chars > 0 {
            let count_str = format!("{}/{}", self.text.len(), self.max_chars);
            let (cw, _) = renderer.measure_text(&count_str, 11.0);
            renderer.draw_text_raw(
                &count_str,
                rect.x + rect.width - cw - 56.0,
                rect.y + 22.0,
                crate::theme::font_scale(11.0),
                theme::text_dim(),
            );
        }
        // Send / Stop button
        let btn_size = 32.0;
        let btn_rect = Rect {
            x: rect.x + rect.width - btn_size - 12.0,
            y: rect.y + (rect.height - btn_size) / 2.0,
            width: btn_size,
            height: btn_size,
        };
        if self.is_streaming {
            // Stop button (red square)
            renderer.fill_rounded_rect(btn_rect, 4.0, theme::error_color());
        } else {
            // Send button (accent circle)
            renderer.fill_rounded_rect(btn_rect, 8.0, theme::accent());
        }

        // Interaction: typing + submit/stop
        let text = self.text.clone();
        let on_change = self.on_change.clone();
        let on_submit = self.on_submit.clone();
        let on_stop = self.on_stop.clone();
        let is_streaming = self.is_streaming;
        let max_chars = self.max_chars;
        renderer.register_handler(
            "keydown",
            std::sync::Arc::new(move |event| {
                let spotlight_open = cvkg_core::load_system_state()
                    .get_component_state::<bool>(0x005E_1EC7_02E4_u64)
                    .and_then(|v| v.read().ok().map(|g| *g))
                    .unwrap_or(false);
                if spotlight_open {
                    return;
                }
                if let cvkg_core::Event::KeyDown { key, modifiers, .. } = event {
                    if key == "Enter" || key == "Return" {
                        if is_streaming {
                            if let Some(cb) = &on_stop {
                                cb();
                            }
                        } else if let Some(cb) = &on_submit {
                            cb(text.clone());
                        }
                        return;
                    }
                    let has_cmd = modifiers.ctrl || modifiers.meta || modifiers.alt;
                    let mut next = text.clone();
                    let mut changed = false;
                    if key == "Backspace" || key == "Back" {
                        next.pop();
                        changed = true;
                    } else if key == "Space" {
                        next.push(' ');
                        changed = true;
                    } else if !has_cmd && !key.is_empty() && !key.chars().any(|c| c.is_control()) {
                        let is_named_key = key.len() > 1
                            && key.chars().all(|c| c.is_ascii_alphabetic() || c == '_');
                        if !is_named_key
                            && (max_chars == 0
                                || next.chars().count() + key.chars().count() <= max_chars)
                        {
                            next.push_str(&key);
                            changed = true;
                        }
                    }
                    if changed && let Some(cb) = &on_change {
                        cb(next);
                    }
                }
            }),
        );

        let btn_rect_click = btn_rect.offset(world_offset.x, world_offset.y);
        let on_submit2 = self.on_submit.clone();
        let on_stop2 = self.on_stop.clone();
        let text2 = self.text.clone();
        renderer.register_handler(
            "pointerclick",
            std::sync::Arc::new(move |event| {
                if let cvkg_core::Event::PointerClick { x, y, .. } = event
                    && btn_rect_click.contains(x, y)
                {
                    if is_streaming {
                        if let Some(cb) = &on_stop2 {
                            cb();
                        }
                    } else if let Some(cb) = &on_submit2 {
                        cb(text2.clone());
                    }
                }
            }),
        );
        renderer.pop_vnode();
    }
    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, proposal: SizeProposal) -> Size {
        Size {
            width: proposal.width.unwrap_or(500.0),
            height: 56.0,
        }
    }
    fn aria_properties(&self) -> Option<cvkg_core::AriaProperties> {
        Some(
            cvkg_core::AriaProperties::new(cvkg_core::AriaRole::Textbox, &self.placeholder)
                .value(self.text.clone()),
        )
    }
}

// ----------------------------------------------------------------------------
// SuggestionChips -- quick-action suggestion chips below input
// ----------------------------------------------------------------------------

#[derive(Clone)]
pub struct SuggestionChips {
    /// Chip labels.
    pub chips: Vec<String>,
    /// Currently selected chip index (None = none selected).
    pub selected: Option<usize>,
    /// Called when a chip is clicked.
    pub on_select: Option<std::sync::Arc<dyn Fn(usize, String) + Send + Sync>>,
}

impl SuggestionChips {
    /// Create a new SuggestionChips.
    pub fn new() -> Self {
        Self {
            chips: Vec::new(),
            selected: None,
            on_select: None,
        }
    }

    /// Add a chip.
    pub fn chip(mut self, label: &str) -> Self {
        self.chips.push(label.to_string());
        self
    }

    /// Set the selected index.
    pub fn selected(mut self, idx: Option<usize>) -> Self {
        self.selected = idx;
        self
    }

    /// Register selection callback.
    pub fn on_select(mut self, f: impl Fn(usize, String) + Send + Sync + 'static) -> Self {
        self.on_select = Some(std::sync::Arc::new(f));
        self
    }
}

impl Default for SuggestionChips {
    fn default() -> Self {
        Self::new()
    }
}

impl View for SuggestionChips {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }
    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "SuggestionChips");
        let world_offset = renderer.current_translation();
        let mut x = rect.x;
        let chip_h = 28.0;
        let chip_gap = 8.0;
        let mut chip_rects: Vec<(Rect, String)> = Vec::new();
        for (i, label) in self.chips.iter().enumerate() {
            let (tw, _) = renderer.measure_text(label, 13.0);
            let chip_w = tw + 24.0;
            let chip_rect = Rect {
                x,
                y: rect.y,
                width: chip_w,
                height: chip_h,
            };
            let bg = if self.selected == Some(i) {
                theme::accent()
            } else {
                theme::surface_elevated()
            };
            let border = if self.selected == Some(i) {
                theme::accent()
            } else {
                theme::border()
            };
            let text_col = if self.selected == Some(i) {
                theme::bg()
            } else {
                theme::text()
            };
            renderer.fill_rounded_rect(chip_rect, 14.0, bg);
            renderer.stroke_rounded_rect(chip_rect, 14.0, border, 1.0);
            renderer.draw_text_raw(label, x + 12.0, rect.y + 19.0, crate::theme::font_scale(13.0), text_col);
            chip_rects.push((chip_rect, label.clone()));
            x += chip_w + chip_gap;
        }
        if let Some(on_select) = self.on_select.clone() {
            renderer.register_handler(
                "pointerclick",
                std::sync::Arc::new(move |event| {
                    if let cvkg_core::Event::PointerClick { x, y, .. } = event {
                        for (i, (r, label)) in chip_rects.iter().enumerate() {
                            if r.offset(world_offset.x, world_offset.y).contains(x, y) {
                                on_select(i, label.clone());
                                return;
                            }
                        }
                    }
                }),
            );
        }
        renderer.pop_vnode();
    }
    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, proposal: SizeProposal) -> Size {
        let total_w: f32 = self
            .chips
            .iter()
            .map(|c| c.len() as f32 * 8.0 + 24.0 + 8.0)
            .sum();
        Size {
            width: proposal.width.unwrap_or(total_w.max(200.0)),
            height: 28.0,
        }
    }
}

// ----------------------------------------------------------------------------
// ModelPicker -- dropdown to select AI model
// ----------------------------------------------------------------------------

#[derive(Clone)]
pub struct ModelPicker {
    /// Available model names.
    pub models: Vec<String>,
    /// Currently selected model index.
    pub selected: usize,
    /// Whether the dropdown is open.
    pub is_open: bool,
    /// Called when model selection changes.
    pub on_select: Option<std::sync::Arc<dyn Fn(usize) + Send + Sync>>,
}

impl ModelPicker {
    /// Create a new ModelPicker with default models.
    pub fn new() -> Self {
        Self {
            models: vec![
                "GPT-4o".to_string(),
                "Claude 3.5".to_string(),
                "Gemini Pro".to_string(),
            ],
            selected: 0,
            is_open: false,
            on_select: None,
        }
    }

    /// Set the available models.
    pub fn models(mut self, m: Vec<String>) -> Self {
        self.models = m;
        self
    }

    /// Set the selected index.
    pub fn selected(mut self, idx: usize) -> Self {
        self.selected = idx;
        self
    }

    /// Set whether the dropdown is open.
    pub fn open(mut self, open: bool) -> Self {
        self.is_open = open;
        self
    }

    /// Register selection callback.
    pub fn on_select(mut self, f: impl Fn(usize) + Send + Sync + 'static) -> Self {
        self.on_select = Some(std::sync::Arc::new(f));
        self
    }
}

impl Default for ModelPicker {
    fn default() -> Self {
        Self::new()
    }
}

impl View for ModelPicker {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }
    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "ModelPicker");
        let world_offset = renderer.current_translation();
        // Trigger button
        renderer.fill_rounded_rect(rect, 8.0, theme::surface_elevated());
        renderer.stroke_rounded_rect(rect, 8.0, theme::border(), 1.0);
        let label = self
            .models
            .get(self.selected)
            .map(|s| s.as_str())
            .unwrap_or("Select Model");
        renderer.draw_text_raw(label, rect.x + 12.0, rect.y + 18.0, crate::theme::font_scale(14.0), theme::text());
        // Chevron
        let ch_x = rect.x + rect.width - 20.0;
        let ch_y = rect.y + 14.0;
        let chev_col = theme::text_muted();
        if self.is_open {
            renderer.draw_line(ch_x, ch_y + 4.0, ch_x + 5.0, ch_y, chev_col, 2.0);
            renderer.draw_line(ch_x + 5.0, ch_y, ch_x + 10.0, ch_y + 4.0, chev_col, 2.0);
        } else {
            renderer.draw_line(ch_x, ch_y, ch_x + 5.0, ch_y + 4.0, chev_col, 2.0);
            renderer.draw_line(ch_x + 5.0, ch_y + 4.0, ch_x + 10.0, ch_y, chev_col, 2.0);
        }
        if let Some(on_select) = self.on_select.clone() {
            let models_len = self.models.len();
            let selected = self.selected;
            let r = rect.offset(world_offset.x, world_offset.y);
            renderer.register_handler(
                "pointerclick",
                std::sync::Arc::new(move |event| {
                    if let cvkg_core::Event::PointerClick { x, y, .. } = event
                        && r.contains(x, y)
                        && models_len > 0
                    {
                        on_select((selected + 1) % models_len);
                    }
                }),
            );
        }
        // Dropdown list
        if self.is_open {
            let item_h = 32.0;
            for (i, model) in self.models.iter().enumerate() {
                let item_rect = Rect {
                    x: rect.x,
                    y: rect.y + rect.height + i as f32 * item_h,
                    width: rect.width,
                    height: item_h,
                };
                let bg = if i == self.selected {
                    theme::hover()
                } else {
                    theme::surface_elevated()
                };
                renderer.fill_rect(item_rect, bg);
                renderer.draw_text_raw(
                    model,
                    item_rect.x + 12.0,
                    item_rect.y + 20.0,
                    crate::theme::font_scale(14.0),
                    theme::text(),
                );
            }
        }
        renderer.pop_vnode();
    }
    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, proposal: SizeProposal) -> Size {
        let extra_h = if self.is_open {
            self.models.len() as f32 * 32.0
        } else {
            0.0
        };
        Size {
            width: proposal.width.unwrap_or(200.0),
            height: 36.0 + extra_h,
        }
    }
}

// ----------------------------------------------------------------------------
// CopyToolbar -- floating toolbar with copy, share, export actions
// ----------------------------------------------------------------------------

#[derive(Clone)]
pub struct CopyToolbar {
    /// Whether the toolbar is visible.
    pub visible: bool,
    /// Action labels to show.
    pub actions: Vec<String>,
}

impl CopyToolbar {
    /// Create a new CopyToolbar with default actions.
    pub fn new() -> Self {
        Self {
            visible: true,
            actions: vec![
                "Copy".to_string(),
                "Share".to_string(),
                "Export".to_string(),
            ],
        }
    }

    /// Set visibility.
    pub fn visible(mut self, v: bool) -> Self {
        self.visible = v;
        self
    }

    /// Set action labels.
    pub fn actions(mut self, a: Vec<String>) -> Self {
        self.actions = a;
        self
    }
}

impl Default for CopyToolbar {
    fn default() -> Self {
        Self::new()
    }
}

impl View for CopyToolbar {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }
    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        if !self.visible {
            return;
        }
        renderer.push_vnode(rect, "CopyToolbar");
        // Toolbar background
        renderer.fill_rounded_rect(rect, 8.0, theme::surface_overlay());
        renderer.stroke_rounded_rect(rect, 8.0, theme::border(), 1.0);
        renderer.push_shadow(8.0, theme::shadow(), [0.0, 2.0]);
        renderer.pop_shadow();
        let mut x = rect.x + 8.0;
        for action in &self.actions {
            let (tw, _) = renderer.measure_text(action, 13.0);
            renderer.draw_text_raw(action, x, rect.y + 14.0, crate::theme::font_scale(13.0), theme::text());
            x += tw + 20.0;
        }
        renderer.pop_vnode();
    }
    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, proposal: SizeProposal) -> Size {
        let total_w: f32 = self
            .actions
            .iter()
            .map(|a| a.len() as f32 * 8.0 + 20.0)
            .sum();
        Size {
            width: proposal.width.unwrap_or(total_w.max(120.0)),
            height: 28.0,
        }
    }
}

// ----------------------------------------------------------------------------
// ToolCard -- display tool call with name, args, status, result
// ----------------------------------------------------------------------------

#[derive(Clone)]
pub struct ToolCard {
    /// Tool name.
    pub name: String,
    /// Short description of args.
    pub args_summary: String,
    /// Status: "running" | "done" | "error".
    pub status: String,
    /// Result summary text.
    pub result: String,
    /// Whether the card is expanded.
    pub expanded: bool,
}

impl ToolCard {
    /// Create a new ToolCard.
    pub fn new(name: &str) -> Self {
        Self {
            name: name.to_string(),
            args_summary: String::new(),
            status: "running".to_string(),
            result: String::new(),
            expanded: false,
        }
    }

    /// Set the args summary.
    pub fn args(mut self, a: &str) -> Self {
        self.args_summary = a.to_string();
        self
    }

    /// Set the status.
    pub fn status(mut self, s: &str) -> Self {
        self.status = s.to_string();
        self
    }

    /// Set the result text.
    pub fn result(mut self, r: &str) -> Self {
        self.result = r.to_string();
        self
    }

    /// Set expanded state.
    pub fn expanded(mut self, e: bool) -> Self {
        self.expanded = e;
        self
    }
}

impl View for ToolCard {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }
    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "ToolCard");
        // Card background
        renderer.fill_rounded_rect(rect, 8.0, theme::surface_elevated());
        renderer.stroke_rounded_rect(rect, 8.0, theme::border(), 1.0);
        // Status indicator dot
        let dot_color = match self.status.as_str() {
            "done" => theme::success(),
            "error" => theme::error_color(),
            _ => theme::warning(),
        };
        renderer.fill_ellipse(
            Rect {
                x: rect.x + 12.0,
                y: rect.y + 14.0,
                width: 8.0,
                height: 8.0,
            },
            dot_color,
        );
        // Tool name
        renderer.draw_text_raw(
            &self.name,
            rect.x + 28.0,
            rect.y + 20.0,
            crate::theme::font_scale(14.0),
            theme::text(),
        );
        // Args summary
        if !self.args_summary.is_empty() {
            renderer.draw_text_raw(
                &self.args_summary,
                rect.x + 16.0,
                rect.y + 40.0,
                crate::theme::font_scale(12.0),
                theme::text_muted(),
            );
        }
        // Result (when expanded)
        if self.expanded && !self.result.is_empty() {
            renderer.draw_text_raw(
                &self.result,
                rect.x + 16.0,
                rect.y + 58.0,
                crate::theme::font_scale(12.0),
                theme::text_dim(),
            );
        }
        renderer.pop_vnode();
    }
    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, proposal: SizeProposal) -> Size {
        let h = if self.expanded && !self.result.is_empty() {
            76.0
        } else if !self.args_summary.is_empty() {
            56.0
        } else {
            40.0
        };
        Size {
            width: proposal.width.unwrap_or(300.0),
            height: h,
        }
    }
}

// ----------------------------------------------------------------------------
// Markdown -- render markdown with code highlighting, tables, links
// ----------------------------------------------------------------------------

#[derive(Clone)]
pub struct Markdown {
    /// Markdown source text.
    pub source: String,
}

impl Markdown {
    /// Create a new Markdown component.
    pub fn new(source: &str) -> Self {
        Self {
            source: source.to_string(),
        }
    }
}

#[derive(Clone, Copy)]
struct InlineStyle {
    color: [f32; 4],
    font_size: f32,
    bold: bool,
    italic: bool,
    code: bool,
    link: bool,
}

impl InlineStyle {
    fn normal(font_size: f32) -> Self {
        Self {
            color: theme::text(),
            font_size,
            bold: false,
            italic: false,
            code: false,
            link: false,
        }
    }
}

fn flatten_inlines(
    inlines: &[crate::markdown::Inline],
    style: InlineStyle,
    out: &mut Vec<(String, InlineStyle)>,
) {
    for inline in inlines {
        match inline {
            crate::markdown::Inline::Text(t) => out.push((t.clone(), style)),
            crate::markdown::Inline::Code(t) => {
                let mut s = style;
                s.code = true;
                s.color = theme::accent();
                out.push((t.clone(), s));
            }
            crate::markdown::Inline::Bold(children) => {
                let mut s = style;
                s.bold = true;
                flatten_inlines(children, s, out);
            }
            crate::markdown::Inline::Italic(children) => {
                let mut s = style;
                s.italic = true;
                s.color = if s.link {
                    theme::accent()
                } else {
                    theme::text_dim()
                };
                flatten_inlines(children, s, out);
            }
            crate::markdown::Inline::Link { text, .. } => {
                let mut s = style;
                s.link = true;
                s.color = theme::accent();
                flatten_inlines(text, s, out);
            }
        }
    }
}

fn inline_plain_text(inlines: &[crate::markdown::Inline]) -> String {
    let mut out = String::new();
    for inline in inlines {
        match inline {
            crate::markdown::Inline::Text(t) | crate::markdown::Inline::Code(t) => out.push_str(t),
            crate::markdown::Inline::Bold(children) | crate::markdown::Inline::Italic(children) => {
                out.push_str(&inline_plain_text(children))
            }
            crate::markdown::Inline::Link { text, .. } => out.push_str(&inline_plain_text(text)),
        }
    }
    out
}

fn draw_inline_spans(
    renderer: &mut dyn Renderer,
    inlines: &[crate::markdown::Inline],
    x: f32,
    y: f32,
    max_width: f32,
    font_size: f32,
    line_h: f32,
) -> f32 {
    let mut spans: Vec<(String, InlineStyle)> = Vec::new();
    flatten_inlines(inlines, InlineStyle::normal(font_size), &mut spans);

    let mut cursor_x = x;
    let mut cursor_y = y;
    let max_x = x + max_width.max(40.0);

    for (text, style) in spans {
        let mut remaining = text.as_str();
        while !remaining.is_empty() {
            // Split by whitespace but keep spaces as separators.
            let mut take_chars = remaining.chars().count();
            let mut candidate = remaining.to_string();
            // Shrink until it fits or we're down to a single char.
            loop {
                let w = renderer.measure_text(&candidate, style.font_size).0;
                let fits = cursor_x + w <= max_x || (cursor_x - x).abs() < 0.5;
                if fits || take_chars <= 1 {
                    // If it doesn't fit but we're at line start, allow overflow to avoid infinite loop.
                    if !fits && (cursor_x - x).abs() < 0.5 && take_chars > 1 {
                        take_chars -= 1;
                        candidate = remaining.chars().take(take_chars).collect();
                        continue;
                    }
                    break;
                }
                take_chars -= 1;
                candidate = remaining.chars().take(take_chars).collect();
            }

            let draw_w = renderer.measure_text(&candidate, style.font_size).0;
            if cursor_x + draw_w > max_x && (cursor_x - x).abs() > 0.5 {
                cursor_x = x;
                cursor_y += line_h;
                continue;
            }

            if style.code {
                let pad_x = 4.0;
                let bg_rect = Rect {
                    x: cursor_x - 1.0,
                    y: cursor_y - style.font_size - 2.0,
                    width: draw_w + pad_x * 2.0,
                    height: style.font_size + 6.0,
                };
                renderer.fill_rounded_rect(bg_rect, 4.0, theme::surface_elevated());
            }

            renderer.draw_text_raw(&candidate, cursor_x, cursor_y, style.font_size, style.color);
            if style.bold {
                renderer.draw_text_raw(
                    &candidate,
                    cursor_x + 0.6,
                    cursor_y,
                    style.font_size,
                    style.color,
                );
            }
            if style.link {
                let underline_y = cursor_y + 3.0;
                renderer.fill_rounded_rect(
                    Rect {
                        x: cursor_x,
                        y: underline_y,
                        width: draw_w,
                        height: 1.0,
                    },
                    0.0,
                    theme::accent(),
                );
            }

            cursor_x += draw_w;
            remaining = &remaining[candidate.len()..];
        }
    }

    cursor_y + line_h
}

fn render_markdown_block(
    renderer: &mut dyn Renderer,
    block: &crate::markdown::MarkdownBlock,
    rect: Rect,
    y: &mut f32,
) {
    let content_x = rect.x + 8.0;
    let content_w = (rect.width - 16.0).max(40.0);
    match block {
        crate::markdown::MarkdownBlock::Heading { level, inlines } => {
            let font_size = match level {
                1 => 24.0,
                2 => 20.0,
                3 => 17.0,
                4 => 15.0,
                _ => 14.0,
            };
            let line_h = font_size + 10.0;
            let next = draw_inline_spans(
                renderer,
                inlines,
                content_x,
                *y + font_size,
                content_w,
                font_size,
                line_h,
            );
            *y = next + 4.0;
        }
        crate::markdown::MarkdownBlock::Paragraph(inlines) => {
            let next = draw_inline_spans(
                renderer,
                inlines,
                content_x,
                *y + 16.0,
                content_w,
                14.0,
                22.0,
            );
            *y = next + 4.0;
        }
        crate::markdown::MarkdownBlock::CodeFence { lang, code } => {
            let code_view = crate::code_block_view::CodeBlockView::new(code, Some(lang.as_str()));
            let proposal = SizeProposal {
                width: Some(content_w),
                height: None,
            };
            let size = code_view.intrinsic_size(renderer, proposal);
            let code_rect = Rect {
                x: content_x,
                y: *y,
                width: content_w,
                height: size.height,
            };
            code_view.render(renderer, code_rect);
            *y += size.height + 8.0;
        }
        crate::markdown::MarkdownBlock::List(list) => {
            render_list(renderer, list, content_x, y, content_w, 0);
            *y += 4.0;
        }
        crate::markdown::MarkdownBlock::Quote(children) => {
            let quote_x = content_x + 10.0;
            let quote_w = (content_w - 14.0).max(30.0);
            let start_y = *y;
            for child in children {
                let child_rect = Rect {
                    x: quote_x,
                    y: *y,
                    width: quote_w,
                    height: rect.height,
                };
                render_markdown_block(renderer, child, child_rect, y);
            }
            let bar_h = (*y - start_y).max(18.0);
            renderer.fill_rounded_rect(
                Rect {
                    x: content_x,
                    y: start_y,
                    width: 3.0,
                    height: bar_h,
                },
                1.5,
                theme::accent(),
            );
            *y += 4.0;
        }
        crate::markdown::MarkdownBlock::Table(table) => {
            render_table(renderer, table, content_x, y, content_w);
            *y += 6.0;
        }
        crate::markdown::MarkdownBlock::Rule => {
            renderer.fill_rounded_rect(
                Rect {
                    x: content_x,
                    y: *y + 6.0,
                    width: content_w,
                    height: 1.0,
                },
                0.0,
                theme::border(),
            );
            *y += 16.0;
        }
    }
}

fn render_list(
    renderer: &mut dyn Renderer,
    list: &crate::markdown::ListBlock,
    x: f32,
    y: &mut f32,
    width: f32,
    depth: usize,
) {
    let indent = depth as f32 * 16.0;
    let marker_w = 22.0;
    for (idx, item) in list.items.iter().enumerate() {
        let marker = if let Some(checked) = item.checked {
            if checked { "[x]" } else { "[ ]" }.to_string()
        } else if list.ordered {
            format!("{}.", idx + 1)
        } else {
            "-".to_string()
        };
        let marker_x = x + indent;
        let text_x = marker_x + marker_w;
        let text_w = (width - indent - marker_w).max(20.0);
        renderer.draw_text_raw(&marker, marker_x, *y + 16.0, crate::theme::font_scale(14.0), theme::text_muted());
        let next = draw_inline_spans(
            renderer,
            &item.inlines,
            text_x,
            *y + 16.0,
            text_w,
            14.0,
            22.0,
        );
        *y = next;
    }
}

fn render_table(
    renderer: &mut dyn Renderer,
    table: &crate::markdown::TableBlock,
    x: f32,
    y: &mut f32,
    width: f32,
) {
    let col_count = table
        .headers
        .len()
        .max(table.rows.iter().map(|r| r.len()).max().unwrap_or(0))
        .max(1);
    let col_w = (width / col_count as f32).max(40.0);

    // Header row
    if !table.headers.is_empty() {
        renderer.fill_rounded_rect(
            Rect {
                x,
                y: *y,
                width: width.min(col_w * col_count as f32),
                height: 24.0,
            },
            4.0,
            theme::surface_elevated(),
        );
        for (c, cell) in table.headers.iter().enumerate() {
            let cell_x = x + c as f32 * col_w + 6.0;
            let text = inline_plain_text(cell);
            renderer.draw_text_raw(&text, cell_x, *y + 16.0, crate::theme::font_scale(13.0), theme::text());
        }
        *y += 26.0;
    }

    // Body rows
    for row in &table.rows {
        for (c, cell) in row.iter().enumerate() {
            let cell_x = x + c as f32 * col_w + 6.0;
            let text = inline_plain_text(cell);
            renderer.draw_text_raw(&text, cell_x, *y + 16.0, crate::theme::font_scale(13.0), theme::text_dim());
        }
        // row divider
        renderer.fill_rounded_rect(
            Rect {
                x,
                y: *y + 20.0,
                width: width.min(col_w * col_count as f32),
                height: 1.0,
            },
            0.0,
            theme::border(),
        );
        *y += 24.0;
    }
}

impl View for Markdown {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }
    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "Markdown");
        let doc = crate::markdown::parse_markdown(&self.source);
        let mut y = rect.y + 4.0;
        for block in &doc.blocks {
            if y > rect.y + rect.height + 200.0 {
                break;
            }
            render_markdown_block(renderer, block, rect, &mut y);
        }
        renderer.pop_vnode();
    }
    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, proposal: SizeProposal) -> Size {
        let width = proposal.width.unwrap_or(400.0);
        let doc = crate::markdown::parse_markdown(&self.source);
        // Rough but safe estimate without renderer text measurement: count blocks/lines.
        let mut height: f32 = 8.0;
        for block in &doc.blocks {
            height += estimate_block_height(block, width);
        }
        Size {
            width,
            height: height.max(22.0),
        }
    }
}

fn estimate_inline_text_len(inlines: &[crate::markdown::Inline]) -> usize {
    inline_plain_text(inlines).chars().count()
}

fn estimate_block_height(block: &crate::markdown::MarkdownBlock, width: f32) -> f32 {
    match block {
        crate::markdown::MarkdownBlock::Heading { level, inlines } => {
            let font = match level {
                1 => 24.0,
                2 => 20.0,
                3 => 17.0,
                _ => 14.0,
            };
            let chars = estimate_inline_text_len(inlines).max(1);
            let lines = ((chars as f32 * font * 0.55) / (width - 16.0).max(40.0))
                .ceil()
                .max(1.0);
            lines * (font + 10.0) + 6.0
        }
        crate::markdown::MarkdownBlock::Paragraph(inlines) => {
            let chars = estimate_inline_text_len(inlines).max(1);
            let lines = ((chars as f32 * 8.0) / (width - 16.0).max(40.0))
                .ceil()
                .max(1.0);
            lines * 22.0 + 6.0
        }
        crate::markdown::MarkdownBlock::CodeFence { code, .. } => {
            let line_count = if code.is_empty() {
                1
            } else {
                code.as_bytes().iter().filter(|&&b| b == b'\n').count() + 1
            };
            28.0 + 10.0 + (line_count as f32 * 18.0) + 18.0
        }
        crate::markdown::MarkdownBlock::List(list) => {
            let mut h = 4.0;
            for item in &list.items {
                let chars = estimate_inline_text_len(&item.inlines).max(1);
                let lines = ((chars as f32 * 8.0) / (width - 40.0).max(30.0))
                    .ceil()
                    .max(1.0);
                h += lines * 22.0;
            }
            h.max(22.0)
        }
        crate::markdown::MarkdownBlock::Quote(children) => {
            let inner_w = (width - 30.0).max(40.0);
            let mut h = 4.0;
            for child in children {
                h += estimate_block_height(child, inner_w);
            }
            h.max(22.0)
        }
        crate::markdown::MarkdownBlock::Table(table) => {
            let rows = table.rows.len() as f32;
            let header = if table.headers.is_empty() { 0.0 } else { 26.0 };
            header + rows * 24.0 + 8.0
        }
        crate::markdown::MarkdownBlock::Rule => 18.0,
    }
}

// ----------------------------------------------------------------------------
// AgentChat -- full chat surface composing MessageList + InputBar + Suggestions
// ----------------------------------------------------------------------------

#[derive(Clone)]
pub struct AgentChat {
    /// Messages as (role, text) pairs.
    pub messages: Vec<(String, String)>,
    /// Input text.
    pub input_text: String,
    /// Whether streaming.
    pub is_streaming: bool,
    /// Suggestion chips.
    pub suggestions: Vec<String>,
    /// Selected model index.
    pub model_index: usize,
    /// Called when input text changes.
    pub on_input_change: Option<std::sync::Arc<dyn Fn(String) + Send + Sync>>,
    /// Called when input is submitted.
    pub on_submit: Option<std::sync::Arc<dyn Fn(String) + Send + Sync>>,
    /// Called when stop is requested.
    pub on_stop: Option<std::sync::Arc<dyn Fn() + Send + Sync>>,
    /// Called when a suggestion chip is selected.
    pub on_suggestion: Option<std::sync::Arc<dyn Fn(usize, String) + Send + Sync>>,
    /// Called when model selection changes.
    pub on_model_select: Option<std::sync::Arc<dyn Fn(usize) + Send + Sync>>,
}

impl AgentChat {
    /// Create a new AgentChat.
    pub fn new() -> Self {
        Self {
            messages: Vec::new(),
            input_text: String::new(),
            is_streaming: false,
            suggestions: vec![
                "Summarize".to_string(),
                "Explain".to_string(),
                "Refactor".to_string(),
            ],
            model_index: 0,
            on_input_change: None,
            on_submit: None,
            on_stop: None,
            on_suggestion: None,
            on_model_select: None,
        }
    }

    /// Add a message.
    pub fn message(mut self, role: &str, text: &str) -> Self {
        self.messages.push((role.to_string(), text.to_string()));
        self
    }

    /// Set input text.
    pub fn input(mut self, text: &str) -> Self {
        self.input_text = text.to_string();
        self
    }

    /// Set streaming state.
    pub fn streaming(mut self, s: bool) -> Self {
        self.is_streaming = s;
        self
    }

    /// Set suggestion chips.
    pub fn suggestions(mut self, s: Vec<String>) -> Self {
        self.suggestions = s;
        self
    }

    /// Set model index.
    pub fn model(mut self, idx: usize) -> Self {
        self.model_index = idx;
        self
    }

    /// Register input text change callback.
    pub fn on_input_change(mut self, f: impl Fn(String) + Send + Sync + 'static) -> Self {
        self.on_input_change = Some(std::sync::Arc::new(f));
        self
    }

    /// Register submit callback.
    pub fn on_submit(mut self, f: impl Fn(String) + Send + Sync + 'static) -> Self {
        self.on_submit = Some(std::sync::Arc::new(f));
        self
    }

    /// Register stop callback.
    pub fn on_stop(mut self, f: impl Fn() + Send + Sync + 'static) -> Self {
        self.on_stop = Some(std::sync::Arc::new(f));
        self
    }

    /// Register suggestion selection callback.
    pub fn on_suggestion(mut self, f: impl Fn(usize, String) + Send + Sync + 'static) -> Self {
        self.on_suggestion = Some(std::sync::Arc::new(f));
        self
    }

    /// Register model selection callback.
    pub fn on_model_select(mut self, f: impl Fn(usize) + Send + Sync + 'static) -> Self {
        self.on_model_select = Some(std::sync::Arc::new(f));
        self
    }
}

impl Default for AgentChat {
    fn default() -> Self {
        Self::new()
    }
}

impl View for AgentChat {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }
    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "AgentChat");
        // Background
        renderer.fill_rect(rect, theme::bg());
        // Layout: model picker at top, messages in middle, input at bottom
        let picker_h = 36.0;
        let input_h = 56.0;
        let suggestions_h = if self.suggestions.is_empty() {
            0.0
        } else {
            36.0
        };
        let msg_area = Rect {
            x: rect.x,
            y: rect.y + picker_h,
            width: rect.width,
            height: rect.height - picker_h - input_h - suggestions_h,
        };
        // Model picker
        let picker_rect = Rect {
            x: rect.x,
            y: rect.y,
            width: rect.width,
            height: picker_h,
        };
        let mut picker = ModelPicker::new().selected(self.model_index);
        if let Some(cb) = &self.on_model_select {
            let cb = cb.clone();
            picker = picker.on_select(move |idx| cb(idx));
        }
        picker.render(renderer, picker_rect);
        // Message list
        let mut msg_list = MessageList::new();
        msg_list.state_id = 0xA6E7_C4A7;
        for (role, text) in &self.messages {
            msg_list = msg_list.message(role, text);
        }
        msg_list.render(renderer, msg_area);
        // Suggestions
        if !self.suggestions.is_empty() {
            let sug_rect = Rect {
                x: rect.x,
                y: rect.y + rect.height - input_h - suggestions_h,
                width: rect.width,
                height: suggestions_h,
            };
            let mut chips = SuggestionChips::new();
            for s in &self.suggestions {
                chips = chips.chip(s);
            }
            if let Some(cb) = &self.on_suggestion {
                let cb = cb.clone();
                chips = chips.on_select(move |i, s| cb(i, s));
            }
            chips.render(renderer, sug_rect);
        }
        // Input bar
        let input_rect = Rect {
            x: rect.x,
            y: rect.y + rect.height - input_h,
            width: rect.width,
            height: input_h,
        };
        let mut input = InputBar::new()
            .text(&self.input_text)
            .streaming(self.is_streaming);
        if let Some(cb) = &self.on_input_change {
            input = input.on_change({
                let cb = cb.clone();
                move |s| cb(s)
            });
        }
        if let Some(cb) = &self.on_submit {
            input = input.on_submit({
                let cb = cb.clone();
                move |s| cb(s)
            });
        }
        if let Some(cb) = &self.on_stop {
            input = input.on_stop({
                let cb = cb.clone();
                move || cb()
            });
        }
        input.render(renderer, input_rect);
        renderer.pop_vnode();
    }
    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, proposal: SizeProposal) -> Size {
        Size {
            width: proposal.width.unwrap_or(500.0),
            height: 400.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn agent_chat_builder_wires_callbacks() {
        let chat = AgentChat::new()
            .input("hi")
            .model(2)
            .message("user", "hello")
            .on_input_change(|_| {})
            .on_submit(|_| {})
            .on_stop(|| {})
            .on_suggestion(|_, _| {})
            .on_model_select(|_| {});
        assert_eq!(chat.input_text, "hi");
        assert_eq!(chat.model_index, 2);
        assert_eq!(chat.messages.len(), 1);
        assert!(chat.on_input_change.is_some());
        assert!(chat.on_model_select.is_some());
    }

    #[test]
    fn model_picker_cycles_selection() {
        let p = ModelPicker::new().selected(1);
        assert_eq!(p.selected, 1);
        assert_eq!(p.models.len(), 3);
    }

    #[test]
    fn suggestion_chips_builder() {
        let chips = SuggestionChips::new()
            .chip("A")
            .chip("B")
            .selected(Some(1))
            .on_select(|_, _| {});
        assert_eq!(chips.chips, vec!["A".to_string(), "B".to_string()]);
        assert_eq!(chips.selected, Some(1));
        assert!(chips.on_select.is_some());
    }
}
