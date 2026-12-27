//! SyncWeave -- Real-Time Collaboration Primitives.
//!
//! Provides a CRDT-backed collaborative text buffer with remote cursor
//! visualization. Uses a simplified LogootSplit CRDT for deterministic
//! merge of concurrent edits.

use crate::theme;
use cvkg_core::{AriaProperties, AriaRole, Event, Never, Rect, Renderer, View};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// A single character in the CRDT buffer with a unique position identifier.
#[derive(Debug, Clone)]
pub struct WeaveChar {
    position: Vec<u64>,
    value: char,
    #[allow(dead_code)]
    site_id: u64,
    #[allow(dead_code)]
    timestamp: u64,
    deleted: bool,
}

/// A CRDT-backed collaborative text buffer.
///
/// Uses LogootSplit (simplified) for deterministic merge of concurrent edits.
/// Each character has a unique position ID that is totally ordered, so
/// concurrent inserts at the same position are ordered by ID without conflicts.
#[derive(Debug, Clone)]
pub struct SyncWeave {
    chars: Vec<WeaveChar>,
    site_id: u64,
    clock: u64,
}

impl SyncWeave {
    pub fn new(site_id: u64) -> Self {
        Self {
            chars: Vec::new(),
            site_id,
            clock: 0,
        }
    }

    /// Insert a character at the given visible position.
    pub fn local_insert(&mut self, visible_pos: usize, ch: char) -> WeaveOp {
        self.clock += 1;
        let position = self.allocate_position(visible_pos);
        let weave_char = WeaveChar {
            position,
            value: ch,
            site_id: self.site_id,
            timestamp: self.clock,
            deleted: false,
        };
        self.chars.insert(visible_pos, weave_char.clone());
        WeaveOp::Insert { ch: weave_char }
    }

    /// Delete the character at the given visible position.
    pub fn local_delete(&mut self, visible_pos: usize) -> Option<WeaveOp> {
        let actual = self.visible_to_actual(visible_pos)?;
        self.clock += 1;
        self.chars[actual].deleted = true;
        Some(WeaveOp::Delete {
            position: self.chars[actual].position.clone(),
        })
    }

    /// Apply a remote operation from another collaborator.
    pub fn apply_remote(&mut self, op: &WeaveOp) {
        match op {
            WeaveOp::Insert { ch } => {
                let idx = self.chars.partition_point(|c| c.position < ch.position);
                self.chars.insert(idx, ch.clone());
            }
            WeaveOp::Delete { position } => {
                if let Some(c) = self.chars.iter_mut().find(|c| &c.position == position) {
                    c.deleted = true;
                }
            }
        }
    }

    /// Get the visible text (excluding deleted characters).
    pub fn text(&self) -> String {
        self.chars
            .iter()
            .filter(|c| !c.deleted)
            .map(|c| c.value)
            .collect()
    }

    /// Get the number of visible characters.
    pub fn len(&self) -> usize {
        self.chars.iter().filter(|c| !c.deleted).count()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    fn allocate_position(&self, visible_pos: usize) -> Vec<u64> {
        let prev = if visible_pos > 0 {
            self.chars.get(visible_pos - 1).map(|c| &c.position)
        } else {
            None
        };
        let next = self.chars.get(visible_pos).map(|c| &c.position);

        match (prev, next) {
            (Some(p), Some(n)) => midpoint(p, n),
            (Some(p), None) => increment_last(p),
            (None, Some(n)) => vec![n[0] / 2],
            (None, None) => vec![u64::MAX / 2],
        }
    }

    fn visible_to_actual(&self, visible_pos: usize) -> Option<usize> {
        let mut visible = 0;
        for (i, c) in self.chars.iter().enumerate() {
            if !c.deleted {
                if visible == visible_pos {
                    return Some(i);
                }
                visible += 1;
            }
        }
        None
    }
}

/// A collaborative operation that can be broadcast to other editors.
#[derive(Debug, Clone)]
pub enum WeaveOp {
    Insert { ch: WeaveChar },
    Delete { position: Vec<u64> },
}

/// A cursor position from a remote collaborator.
#[derive(Debug, Clone)]
pub struct PeerCursor {
    pub site_id: u64,
    pub name: String,
    pub color: [f32; 4],
    pub position: usize,
}

/// The collaborative text editor component.
#[derive(Clone)]
pub struct SyncEditor {
    buffer: Arc<Mutex<SyncWeave>>,
    remote_cursors: Arc<Mutex<HashMap<u64, PeerCursor>>>,
    cursor_pos: Arc<Mutex<usize>>,
    /// Unique site ID for this editor instance.
    site_id: u64,
    /// Transport callback for locally generated CRDT operations.
    on_local_op: Option<Arc<dyn Fn(WeaveOp) + Send + Sync>>,
}

impl SyncEditor {
    pub fn new(site_id: u64) -> Self {
        Self {
            buffer: Arc::new(Mutex::new(SyncWeave::new(site_id))),
            remote_cursors: Arc::new(Mutex::new(HashMap::new())),
            cursor_pos: Arc::new(Mutex::new(0)),
            site_id,
            on_local_op: None,
        }
    }

    /// Site ID of this editor instance.
    pub fn site_id(&self) -> u64 {
        self.site_id
    }

    /// Get access to the shared buffer.
    pub fn buffer(&self) -> Arc<Mutex<SyncWeave>> {
        self.buffer.clone()
    }

    /// Update a remote cursor position.
    pub fn update_peer_cursor(&self, cursor: PeerCursor) {
        if let Ok(mut cursors) = self.remote_cursors.lock() {
            cursors.insert(cursor.site_id, cursor);
        }
    }

    /// Remove a remote cursor.
    pub fn remove_peer(&self, site_id: u64) {
        if let Ok(mut cursors) = self.remote_cursors.lock() {
            cursors.remove(&site_id);
        }
    }

    /// Get the current local cursor position.
    pub fn cursor_pos(&self) -> usize {
        self.cursor_pos.lock().map(|p| *p).unwrap_or(0)
    }

    /// Apply a remote CRDT operation received from the transport layer.
    pub fn apply_remote_op(&self, op: &WeaveOp) {
        if let Ok(mut buffer) = self.buffer.lock() {
            buffer.apply_remote(op);
        }
    }

    /// Register a callback invoked for each local CRDT operation, acting as
    /// the app-layer broadcast transport seam (no networking in core).
    pub fn on_local_op(mut self, cb: impl Fn(WeaveOp) + Send + Sync + 'static) -> Self {
        self.on_local_op = Some(Arc::new(cb));
        self
    }

    /// Insert a single printable character at the local cursor, emitting a
    /// [`WeaveOp`] and advancing the cursor.
    pub fn insert_char(&self, ch: char) {
        if let (Ok(mut buffer), Ok(mut pos)) = (self.buffer.lock(), self.cursor_pos.lock()) {
            let at = (*pos).min(buffer.len());
            let op = buffer.local_insert(at, ch);
            *pos = at + 1;
            if let Some(cb) = &self.on_local_op {
                cb(op);
            }
        }
    }

    /// Delete the character immediately before the local cursor.
    pub fn delete_before_cursor(&self) {
        if let (Ok(mut buffer), Ok(mut pos)) = (self.buffer.lock(), self.cursor_pos.lock())
            && *pos > 0
        {
            *pos -= 1;
            if let Some(op) = buffer.local_delete(*pos)
                && let Some(cb) = &self.on_local_op
            {
                cb(op);
            }
        }
    }
}

impl View for SyncEditor {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "SyncEditor");
        let _world_origin = renderer.current_translation();
        let buffer = match self.buffer.lock() {
            Ok(b) => b.clone(),
            Err(_) => {
                renderer.draw_text_raw("[sync error]", rect.x, rect.y, 14.0, [1.0, 0.0, 0.0, 1.0]);
                renderer.pop_vnode();
                return;
            }
        };

        let text = buffer.text();
        let cursor_pos = self.cursor_pos();
        let cursors = match self.remote_cursors.lock() {
            Ok(c) => c.clone(),
            Err(_) => HashMap::new(),
        };

        // Render background, chrome header and line gutter.
        renderer.fill_rect(rect, theme::surface());
        let header_h = 28.0;
        renderer.fill_rect(
            Rect::new(rect.x, rect.y, rect.width, header_h),
            theme::surface_elevated(),
        );
        renderer.draw_text_raw(
            &format!("Sync editor · site {}", self.site_id),
            rect.x + 10.0,
            rect.y + 7.0,
            12.0,
            theme::text(),
        );
        renderer.draw_text_raw(
            &format!("{} peers", cursors.len()),
            rect.x + rect.width - 80.0,
            rect.y + 7.0,
            11.0,
            theme::text_muted(),
        );
        let gutter_w = 32.0;
        renderer.fill_rect(
            Rect::new(rect.x, rect.y + header_h, gutter_w, rect.height - header_h),
            theme::code_bg(),
        );

        // Render text with line numbers.
        let mut y = rect.y + header_h + 8.0;
        let line_height = 20.0;
        for (i, line) in text.lines().enumerate() {
            renderer.draw_text_raw(
                &format!("{:>2}", i + 1),
                rect.x + 8.0,
                y,
                10.0,
                theme::text_muted(),
            );
            renderer.draw_text_raw(line, rect.x + gutter_w + 8.0, y, 14.0, theme::text());
            y += line_height;
        }

        // Render local cursor
        let text_before = text.chars().take(cursor_pos).collect::<String>();
        let last_nl = text_before.rfind('\n').map(|p| p + 1).unwrap_or(0);
        let chars_on_line = text_before[last_nl..].chars().count();
        let lines_before = text_before.chars().filter(|c| *c == '\n').count();

        let local_cx = rect.x + gutter_w + 8.0 + (chars_on_line as f32) * 8.0;
        let local_cy = rect.y + header_h + 8.0 + (lines_before as f32) * line_height;

        renderer.draw_line(
            local_cx,
            local_cy,
            local_cx,
            local_cy + line_height,
            [0.0, 0.8, 1.0, 1.0],
            2.0,
        );

        // Render remote cursors
        for cursor in cursors.values() {
            let text_before = text.chars().take(cursor.position).collect::<String>();
            let last_nl = text_before.rfind('\n').map(|p| p + 1).unwrap_or(0);
            let chars_on_line = text_before[last_nl..].chars().count();
            let lines_before = text_before.chars().filter(|c| *c == '\n').count();

            let cx = rect.x + gutter_w + 8.0 + (chars_on_line as f32) * 8.0;
            let cy = rect.y + header_h + 8.0 + (lines_before as f32) * line_height;

            renderer.draw_line(cx, cy, cx, cy + line_height, cursor.color, 2.0);

            // Name label placed below the cursor to avoid covering the line's text.
            let label_w = (cursor.name.len() as f32 * 7.0 + 10.0).max(36.0);
            let label_y = (cy + line_height + 2.0).min(rect.y + rect.height - 20.0);
            let label_rect = Rect::new(cx, label_y, label_w, 16.0);
            renderer.fill_rounded_rect(label_rect, 2.0, cursor.color);
            renderer.draw_text_raw(
                &cursor.name,
                label_rect.x + 4.0,
                label_rect.y + 2.0,
                10.0,
                [0.05, 0.07, 0.10, 1.0],
            );
        }
        renderer.fill_rect(
            Rect::new(rect.x, rect.y + rect.height - 20.0, rect.width, 20.0),
            theme::surface_elevated(),
        );
        renderer.draw_text_raw(
            &format!("CRDT · {} chars · cursor {}", buffer.len(), cursor_pos),
            rect.x + 10.0,
            rect.y + rect.height - 16.0,
            10.0,
            theme::text_muted(),
        );

        // Input transport: keyboard and paste mutate the CRDT buffer directly
        // and emit ops via the optional broadcast callback.
        let editor = self.clone();
        renderer.register_handler(
            "keydown",
            Arc::new(move |e| {
                if let Event::KeyDown { key, .. } = e {
                    match key.as_str() {
                        "Backspace" => editor.delete_before_cursor(),
                        "ArrowLeft" => {
                            if let Ok(mut pos) = editor.cursor_pos.lock() {
                                *pos = pos.saturating_sub(1);
                            }
                        }
                        "ArrowRight" => {
                            if let Ok(mut pos) = editor.cursor_pos.lock() {
                                *pos = (*pos + 1)
                                    .min(editor.buffer().lock().map(|b| b.len()).unwrap_or(0));
                            }
                        }
                        k if k.chars().count() == 1 => {
                            if let Some(ch) = k.chars().next() {
                                editor.insert_char(ch);
                            }
                        }
                        _ => {}
                    }
                }
            }),
        );
        let editor = self.clone();
        renderer.register_handler(
            "paste",
            Arc::new(move |e| {
                if let Event::Paste(text) = e {
                    for ch in text.chars() {
                        editor.insert_char(ch);
                    }
                }
            }),
        );
        renderer.pop_vnode();
    }

    fn aria_properties(&self) -> Option<AriaProperties> {
        Some(AriaProperties::new(
            AriaRole::Textbox,
            "Collaborative editor",
        ))
    }
}

fn midpoint(a: &[u64], b: &[u64]) -> Vec<u64> {
    let max_len = a.len().max(b.len());
    let mut a_pad = a.to_vec();
    a_pad.resize(max_len, 0);
    let mut b_pad = b.to_vec();
    b_pad.resize(max_len, 0);

    for i in 0..max_len {
        if a_pad[i] != b_pad[i] {
            let mid = a_pad[i] + (b_pad[i] - a_pad[i]) / 2;
            let mut result = Vec::with_capacity(i + 1);
            for j in 0..i {
                result.push(a_pad[j]);
            }
            result.push(mid);
            return result;
        }
    }
    let mut result = a.to_vec();
    result.push(u64::MAX / 2);
    result
}

fn increment_last(a: &[u64]) -> Vec<u64> {
    let mut result = a.to_vec();
    if let Some(last) = result.last_mut() {
        *last += 1;
    }
    result
}
