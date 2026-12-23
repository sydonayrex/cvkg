use crate::theme;
use crate::{FONT_BASE, RADIUS_SM};
use cvkg_core::{Never, Rect, Renderer, View};
use std::sync::Arc;

/// Multi-line text area with proper state management via system state.
#[derive(Clone)]
pub struct Textarea {
    pub(crate) placeholder: String,
    pub(crate) text: String,
    pub(crate) rows: usize,
    pub(crate) on_change: Arc<dyn Fn(String) + Send + Sync>,
    pub(crate) state_id: u64,
}

impl Textarea {
    pub fn new(placeholder: impl Into<String>) -> Self {
        use std::hash::{Hash, Hasher};
        let mut s = std::collections::hash_map::DefaultHasher::new();
        "textarea".hash(&mut s);
        std::time::SystemTime::now().hash(&mut s);
        Self {
            placeholder: placeholder.into(),
            text: String::new(),
            rows: 4,
            on_change: Arc::new(|_| {}),
            state_id: s.finish(),
        }
    }

    pub fn value(mut self, value: impl Into<String>) -> Self {
        self.text = value.into();
        self
    }

    pub fn rows(mut self, rows: usize) -> Self {
        self.rows = rows.max(2);
        self
    }

    pub fn on_change(mut self, callback: impl Fn(String) + Send + Sync + 'static) -> Self {
        self.on_change = Arc::new(callback);
        self
    }
}

fn line_col_to_byte(text: &str, line: usize, col: usize) -> usize {
    let mut cur_line = 0usize;
    let mut cur_col = 0usize;
    for (i, ch) in text.char_indices() {
        if cur_line == line && cur_col == col {
            return i;
        }
        if ch == '\n' {
            if cur_line == line {
                return i;
            }
            cur_line += 1;
            cur_col = 0;
        } else if cur_line == line {
            cur_col += 1;
        }
    }
    if cur_line == line {
        text.len()
    } else {
        text.len()
    }
}
fn byte_to_line_col(text: &str, pos: usize) -> (usize, usize) {
    let pos = pos.min(text.len());
    let mut line = 0usize;
    let mut col = 0usize;
    for (i, ch) in text.char_indices() {
        if i >= pos {
            break;
        }
        if ch == '\n' {
            line += 1;
            col = 0;
        } else {
            col += 1;
        }
    }
    (line, col)
}
#[allow(dead_code)]
fn line_count(text: &str) -> usize {
    text.lines().count().max(1) + if text.ends_with('\n') { 1 } else { 0 }
        - if text.ends_with('\n') { 0 } else { 0 }
}
fn get_line(text: &str, line: usize) -> String {
    text.split('\n')
        .nth(line)
        .unwrap_or("")
        .trim_end_matches('\r')
        .to_string()
}

impl View for Textarea {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "Textarea");
        renderer.register_a11y("textbox", &self.placeholder);

        let state_id = self.state_id;
        let sys = cvkg_core::load_system_state();
        let mut st = sys
            .get_component_state::<cvkg_core::TextInputState>(state_id)
            .and_then(|a| a.read().ok().map(|g| g.clone()))
            .unwrap_or_else(|| cvkg_core::TextInputState::new(self.text.clone()));
        // seed from prop if empty state but prop has text
        if st.text.is_empty() && !self.text.is_empty() {
            st.text = self.text.clone();
            st.cursor_pos = st.text.len();
        }
        // scroll stored in preedit? no. use selection_anchor of a separate key not available; store scroll in component state by separate id
        let scroll_id = state_id ^ 0x5C40_11u64;
        let scroll_y: f32 = sys
            .get_component_state::<f32>(scroll_id)
            .and_then(|a| a.read().ok().map(|g| *g))
            .unwrap_or(0.0);

        renderer.fill_rounded_rect(rect, RADIUS_SM, theme::surface());
        renderer.stroke_rect(rect, theme::border_strong(), 1.0);

        let line_height = 20.0;
        let padding = 8.0;
        let (cursor_line, cursor_col) = byte_to_line_col(&st.text, st.cursor_pos);
        let total_lines = st.text.split('\n').count().max(1);
        let visible_lines = ((rect.height - padding * 2.0) / line_height)
            .floor()
            .max(1.0) as usize;
        let max_scroll = (total_lines.saturating_sub(visible_lines)) as f32 * line_height;
        let mut scroll_y = scroll_y.clamp(0.0, max_scroll.max(0.0));
        // keep cursor visible
        let cursor_y_px = cursor_line as f32 * line_height;
        if cursor_y_px < scroll_y {
            scroll_y = cursor_y_px;
        }
        if cursor_y_px + line_height > scroll_y + visible_lines as f32 * line_height {
            scroll_y = (cursor_y_px + line_height - visible_lines as f32 * line_height).max(0.0);
        }

        // selection highlight
        if let Some((s0, s1)) = st.selection_range() {
            let (sl, sc) = byte_to_line_col(&st.text, s0);
            let (el, ec) = byte_to_line_col(&st.text, s1);
            for line in sl..=el {
                let line_text = get_line(&st.text, line);
                let start_col = if line == sl { sc } else { 0 };
                let end_col = if line == el {
                    ec
                } else {
                    line_text.chars().count()
                };
                let pre = line_text.chars().take(start_col).collect::<String>();
                let sel = line_text
                    .chars()
                    .skip(start_col)
                    .take(end_col.saturating_sub(start_col))
                    .collect::<String>();
                let (px, _) = renderer.measure_text(&pre, FONT_BASE);
                let y = rect.y + padding + line as f32 * line_height - scroll_y;
                if y + line_height >= rect.y && y <= rect.y + rect.height && !sel.is_empty() {
                    // Bidi-aware: emit one rect per directional run; mirror
                    // each rect within the line box when the line is RTL.
                    let rtl = cvkg_core::BidiDirection::Auto
                        .resolve(&line_text)
                        .is_rtl(&line_text);
                    let line_x0 = rect.x + padding;
                    let line_w = (rect.width - 2.0 * padding).max(0.0);
                    for run in cvkg_core::split_runs(&sel) {
                        let prefix = &sel[..run.start];
                        let (rx, _) = renderer.measure_text(prefix, FONT_BASE);
                        let (rw, _) = renderer.measure_text(&sel[run.start..run.end], FONT_BASE);
                        let rel_x = px + rx;
                        let width = rw.max(2.0);
                        let sel_rect = if rtl {
                            cvkg_core::mirror_rect(
                                Rect {
                                    x: rel_x,
                                    y: 0.0,
                                    width,
                                    height: line_height,
                                },
                                line_w,
                            )
                        } else {
                            Rect {
                                x: rel_x,
                                y: 0.0,
                                width,
                                height: line_height,
                            }
                        };
                        renderer.fill_rect(
                            Rect {
                                x: line_x0 + sel_rect.x,
                                y,
                                width: sel_rect.width,
                                height: line_height,
                            },
                            [0.25, 0.45, 0.9, 0.35],
                        );
                    }
                }
            }
        }

        // text
        if st.text.is_empty() {
            renderer.draw_text_raw(
                &self.placeholder,
                rect.x + padding,
                rect.y + padding,
                FONT_BASE,
                theme::border_strong(),
            );
        } else {
            for (i, line) in st.text.split('\n').enumerate() {
                let y = rect.y + padding + (i as f32 * line_height) - scroll_y;
                if y + line_height < rect.y - 2.0 {
                    continue;
                }
                if y > rect.y + rect.height {
                    break;
                }
                renderer.draw_text_raw(line, rect.x + padding, y, FONT_BASE, theme::text());
            }
        }

        // Persist per-line glyph-run layouts for hit-testing.
        let layouts: Vec<cvkg_core::TextLayout> = st
            .text
            .split('\n')
            .map(|l| renderer.layout_text(l, FONT_BASE))
            .collect();
        let state_id_layout = self.state_id;
        cvkg_core::update_system_state(|s| {
            let mut ns = s.clone();
            let mut st2 = ns
                .get_component_state::<cvkg_core::TextInputState>(state_id_layout)
                .and_then(|a| a.read().ok().map(|g| g.clone()))
                .unwrap_or_default();
            st2.line_layouts = layouts.clone();
            ns.set_component_state(state_id_layout, st2);
            ns
        });

        // cursor
        let line_text = get_line(&st.text, cursor_line);
        let before: String = line_text.chars().take(cursor_col).collect();
        let (tw, _) = renderer.measure_text(&before, FONT_BASE);
        let cx = rect.x + padding + tw;
        let cy = rect.y + padding + cursor_line as f32 * line_height - scroll_y;
        let _time = renderer.elapsed_time();
        renderer.draw_line(cx, cy, cx, cy + 16.0, theme::accent(), 2.0);

        // horizontal scrollbar
        let max_line_w = st
            .text
            .split('\n')
            .map(|l| renderer.measure_text(l, FONT_BASE).0)
            .fold(0.0f32, f32::max);
        let content_w = (rect.width - padding * 2.0).max(1.0);
        if max_line_w > content_w {
            let bar_w = (content_w / max_line_w * content_w).clamp(30.0, content_w);
            renderer.fill_rounded_rect(
                Rect {
                    x: rect.x + padding,
                    y: rect.y + rect.height - 6.0,
                    width: bar_w,
                    height: 4.0,
                },
                2.0,
                theme::text_dim(),
            );
        }
        // vertical scrollbar
        if total_lines > visible_lines {
            let bar_h = (visible_lines as f32 / total_lines as f32 * (rect.height - 8.0))
                .clamp(20.0, rect.height - 8.0);
            let bar_y =
                rect.y + 4.0 + (scroll_y / max_scroll.max(1.0)) * (rect.height - 8.0 - bar_h);
            renderer.fill_rounded_rect(
                Rect {
                    x: rect.x + rect.width - 6.0,
                    y: bar_y,
                    width: 4.0,
                    height: bar_h,
                },
                2.0,
                theme::text_dim(),
            );
        }

        // focus ring
        crate::draw_focus_ring(renderer, rect);

        // handlers
        let on_change = self.on_change.clone();
        let text_before = st.text.clone();
        renderer.register_handler(
            "keydown",
            Arc::new(move |event| {
                let on_change = on_change.clone();
                let spotlight_open = cvkg_core::load_system_state()
                    .get_component_state::<bool>(0x5E1EC7_02E4_u64)
                    .and_then(|v| v.read().ok().map(|g| *g))
                    .unwrap_or(false);
                if spotlight_open {
                    return;
                }
                if let cvkg_core::Event::KeyDown { key, modifiers } = event {
                    let sys = cvkg_core::load_system_state();
                    let mut st = sys
                        .get_component_state::<cvkg_core::TextInputState>(state_id)
                        .and_then(|a| a.read().ok().map(|g| g.clone()))
                        .unwrap_or_else(|| cvkg_core::TextInputState::new(text_before.clone()));
                    let before = st.text.clone();
                    let (line, col) = byte_to_line_col(&st.text, st.cursor_pos);
                    let shift = modifiers.shift;
                    let ctrl = modifiers.ctrl || modifiers.meta;
                    match key.as_str() {
                        "ArrowLeft" => st.move_cursor(cvkg_core::TextDirection::Backward, shift),
                        "ArrowRight" => st.move_cursor(cvkg_core::TextDirection::Forward, shift),
                        "ArrowUp" => {
                            let prev = line.saturating_sub(1);
                            let new_col = col.min(get_line(&st.text, prev).chars().count());
                            let np = line_col_to_byte(&st.text, prev, new_col);
                            if shift && st.selection_anchor.is_none() {
                                st.selection_anchor = Some(st.cursor_pos);
                            }
                            st.cursor_pos = np;
                            if !shift {
                                st.selection_anchor = None;
                            }
                        }
                        "ArrowDown" => {
                            let next =
                                (line + 1).min(st.text.split('\n').count().saturating_sub(1));
                            let new_col = col.min(get_line(&st.text, next).chars().count());
                            let np = line_col_to_byte(&st.text, next, new_col);
                            if shift && st.selection_anchor.is_none() {
                                st.selection_anchor = Some(st.cursor_pos);
                            }
                            st.cursor_pos = np;
                            if !shift {
                                st.selection_anchor = None;
                            }
                        }
                        "Home" => st.move_cursor(cvkg_core::TextDirection::LineStart, shift),
                        "End" => st.move_cursor(cvkg_core::TextDirection::LineEnd, shift),
                        "Backspace" | "Back" => {
                            st.delete(true, 1);
                        }
                        "Delete" => {
                            st.delete(false, 1);
                        }
                        "Return" | "Enter" => {
                            st.insert("\n");
                        }
                        "Tab" => {
                            st.insert("    ");
                        }
                        "Space" => {
                            st.insert(" ");
                        }
                        "a" | "A" if ctrl => {
                            st.select_all();
                        }
                        "z" | "Z" if ctrl => {
                            // undo/redo via UndoManager
                            let mut action = None;
                            cvkg_core::update_system_state(|s| {
                                let mut ns = s.clone();
                                action = if shift {
                                    ns.undo_manager.redo()
                                } else {
                                    ns.undo_manager.undo()
                                };
                                ns
                            });
                            if let Some(a) = action {
                                a();
                            }
                            return;
                        }
                        _ => {
                            if !ctrl
                                && !modifiers.alt
                                && !key.is_empty()
                                && !key.chars().any(|c| c.is_control())
                            {
                                let is_named_key = key.len() > 1
                                    && key.chars().all(|c| c.is_ascii_alphabetic() || c == '_');
                                if !is_named_key {
                                    st.insert(&key);
                                }
                            }
                        }
                    }
                    let changed = st.text != before;
                    let new_text = st.text.clone();
                    let old_state = cvkg_core::load_system_state()
                        .get_component_state::<cvkg_core::TextInputState>(state_id)
                        .and_then(|a| a.read().ok().map(|g| g.clone()))
                        .unwrap_or_else(|| cvkg_core::TextInputState::new(text_before.clone()));
                    let new_state = st.clone();
                    let on_change_outer = on_change.clone();
                    cvkg_core::update_system_state(move |s| {
                        let mut ns = s.clone();
                        ns.set_component_state(state_id, new_state.clone());
                        if changed {
                            let oc1 = on_change_outer.clone();
                            let oc2 = on_change_outer.clone();
                            let u = old_state.clone();
                            let r = new_state.clone();
                            ns.undo_manager.push_coalesceable(
                                "Type",
                                move || {
                                    cvkg_core::update_system_state(|s| {
                                        let mut ns = s.clone();
                                        ns.set_component_state(state_id, u.clone());
                                        ns
                                    });
                                    (oc1)(u.text.clone());
                                },
                                move || {
                                    cvkg_core::update_system_state(|s| {
                                        let mut ns = s.clone();
                                        ns.set_component_state(state_id, r.clone());
                                        ns
                                    });
                                    (oc2)(r.text.clone());
                                },
                            );
                        }
                        ns
                    });
                    if changed {
                        (on_change)(new_text);
                    }
                }
            }),
        );

        // paste
        let on_change_p = self.on_change.clone();
        renderer.register_handler(
            "paste",
            Arc::new(move |event| {
                if let cvkg_core::Event::Paste(t) = event {
                    if t.is_empty() {
                        return;
                    }
                    let sys = cvkg_core::load_system_state();
                    let mut st = sys
                        .get_component_state::<cvkg_core::TextInputState>(state_id)
                        .and_then(|a| a.read().ok().map(|g| g.clone()))
                        .unwrap_or_default();
                    st.insert(&t);
                    let nt = st.text.clone();
                    cvkg_core::update_system_state(|s| {
                        let mut ns = s.clone();
                        ns.set_component_state(state_id, st.clone());
                        ns
                    });
                    (on_change_p)(nt);
                }
            }),
        );

        // IME commit
        let on_change_ime = self.on_change.clone();
        renderer.register_handler(
            "ime",
            Arc::new(move |event| {
                if let cvkg_core::Event::Ime(t) = event {
                    if t.is_empty() {
                        return;
                    }
                    let sys = cvkg_core::load_system_state();
                    let mut st = sys
                        .get_component_state::<cvkg_core::TextInputState>(state_id)
                        .and_then(|a| a.read().ok().map(|g| g.clone()))
                        .unwrap_or_default();
                    st.insert(&t);
                    st.preedit = None;
                    let nt = st.text.clone();
                    cvkg_core::update_system_state(|s| {
                        let mut ns = s.clone();
                        ns.set_component_state(state_id, st.clone());
                        ns
                    });
                    (on_change_ime)(nt);
                }
            }),
        );
        renderer.register_handler(
            "imepreedit",
            Arc::new(move |event| {
                if let cvkg_core::Event::ImePreedit { text, .. } = event {
                    cvkg_core::update_system_state(|s| {
                        let mut ns = s.clone();
                        let mut st = ns
                            .get_component_state::<cvkg_core::TextInputState>(state_id)
                            .and_then(|a| a.read().ok().map(|g| g.clone()))
                            .unwrap_or_default();
                        st.preedit = if text.is_empty() { None } else { Some(text) };
                        ns.set_component_state(state_id, st);
                        ns
                    });
                }
            }),
        );

        // pointer down: focus + caret placement + start drag selection
        let rect_copy = rect;
        let drag_id = state_id ^ 0xD4A6_u64;
        renderer.register_handler(
            "pointerdown",
            Arc::new(move |event| {
                if let cvkg_core::Event::PointerDown { x, y, .. } = event {
                    if !rect_copy.contains(x, y) {
                        return;
                    }
                    let sys = cvkg_core::load_system_state();
                    let mut st = sys
                        .get_component_state::<cvkg_core::TextInputState>(state_id)
                        .and_then(|a| a.read().ok().map(|g| g.clone()))
                        .unwrap_or_default();
                    let scroll_y_cur = sys
                        .get_component_state::<f32>(scroll_id)
                        .and_then(|a| a.read().ok().map(|g| *g))
                        .unwrap_or(0.0);
                    let line_h = 20.0;
                    let padding = 8.0;
                    let line = (((y - rect_copy.y - padding + scroll_y_cur).max(0.0)) / line_h)
                        .floor() as usize;
                    let lines: Vec<String> = st.text.split('\n').map(|s| s.to_string()).collect();
                    let line = line.min(lines.len().saturating_sub(1));
                    let line_text = lines.get(line).cloned().unwrap_or_default();
                    let local_x = (x - rect_copy.x - padding).max(0.0);
                    let byte_in_line = st
                        .line_layouts
                        .get(line)
                        .map(|l| l.hit_test_x(local_x))
                        .unwrap_or_else(|| {
                            let col =
                                (((local_x) / 8.4).round() as usize).min(line_text.chars().count());
                            line_text.chars().take(col).map(|c| c.len_utf8()).sum()
                        });
                    let line_start = line_col_to_byte(&st.text, line, 0);
                    let pos = (line_start + byte_in_line).min(st.text.len());
                    let shift = sys.modifiers_shift;
                    if shift {
                        if st.selection_anchor.is_none() {
                            st.selection_anchor = Some(st.cursor_pos);
                        }
                        st.cursor_pos = pos;
                    } else {
                        st.cursor_pos = pos;
                        st.selection_anchor = Some(pos);
                    }
                    st.focused = true;
                    cvkg_core::update_system_state(|s| {
                        let mut ns = s.clone();
                        ns.set_component_state(state_id, st.clone());
                        ns.set_component_state(scroll_id, scroll_y_cur);
                        ns.set_component_state(drag_id, true);
                        ns
                    });
                }
            }),
        );

        // pointer move: drag selection
        let rect_copy_move = rect;
        let drag_id_move = drag_id;
        renderer.register_handler(
            "pointermove",
            Arc::new(move |event| {
                if let cvkg_core::Event::PointerMove { x, y, .. } = event {
                    let sys = cvkg_core::load_system_state();
                    let dragging = sys
                        .get_component_state::<bool>(drag_id_move)
                        .and_then(|a| a.read().ok().map(|g| *g))
                        .unwrap_or(false);
                    if !dragging {
                        return;
                    }
                    let mut st = sys
                        .get_component_state::<cvkg_core::TextInputState>(state_id)
                        .and_then(|a| a.read().ok().map(|g| g.clone()))
                        .unwrap_or_default();
                    let scroll_y_cur = sys
                        .get_component_state::<f32>(scroll_id)
                        .and_then(|a| a.read().ok().map(|g| *g))
                        .unwrap_or(0.0);
                    let line_h = 20.0;
                    let padding = 8.0;
                    let line = (((y - rect_copy_move.y - padding + scroll_y_cur).max(0.0)) / line_h)
                        .floor() as usize;
                    let lines: Vec<String> = st.text.split('\n').map(|s| s.to_string()).collect();
                    let line = line.min(lines.len().saturating_sub(1));
                    let line_text = lines.get(line).cloned().unwrap_or_default();
                    let col = (((x - rect_copy_move.x - padding).max(0.0)) / 8.4).round() as usize;
                    let col = col.min(line_text.chars().count());
                    st.cursor_pos = line_col_to_byte(&st.text, line, col);
                    cvkg_core::update_system_state(|s| {
                        let mut ns = s.clone();
                        ns.set_component_state(state_id, st.clone());
                        ns
                    });
                }
            }),
        );

        // pointer up: end drag selection
        let drag_id_up = drag_id;
        renderer.register_handler(
            "pointerup",
            Arc::new(move |_event| {
                cvkg_core::update_system_state(|s| {
                    let mut ns = s.clone();
                    let dragging = ns
                        .get_component_state::<bool>(drag_id_up)
                        .and_then(|a| a.read().ok().map(|g| *g))
                        .unwrap_or(false);
                    if dragging {
                        ns.set_component_state(drag_id_up, false);
                        if let Some(a) = ns
                            .get_component_state::<cvkg_core::TextInputState>(state_id)
                            .and_then(|a| a.read().ok().map(|g| g.clone()))
                        {
                            let mut st = a;
                            if st.selection_anchor == Some(st.cursor_pos) {
                                st.selection_anchor = None;
                            }
                            ns.set_component_state(state_id, st);
                        }
                    }
                    ns
                });
            }),
        );

        // wheel scroll
        renderer.register_handler(
            "pointerwheel",
            Arc::new(move |event| {
                if let cvkg_core::Event::PointerWheel { delta_y, .. } = event {
                    cvkg_core::update_system_state(|s| {
                        let mut ns = s.clone();
                        let cur = ns
                            .get_component_state::<f32>(scroll_id)
                            .and_then(|a| a.read().ok().map(|g| *g))
                            .unwrap_or(0.0);
                        ns.set_component_state(scroll_id, (cur - delta_y * 20.0).max(0.0));
                        ns
                    });
                }
            }),
        );

        // persist scroll
        cvkg_core::update_system_state(|s| {
            let mut ns = s.clone();
            ns.set_component_state(scroll_id, scroll_y);
            ns.set_component_state(state_id, st.clone());
            ns
        });
        renderer.pop_vnode();
    }

    fn intrinsic_size(
        &self,
        _renderer: &mut dyn Renderer,
        proposal: cvkg_core::SizeProposal,
    ) -> cvkg_core::Size {
        cvkg_core::Size {
            width: proposal.width.unwrap_or(300.0),
            height: proposal.height.unwrap_or(self.rows as f32 * 20.0 + 16.0),
        }
    }
}
