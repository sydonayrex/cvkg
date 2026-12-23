use crate::theme;
use cvkg_core::{load_system_state, update_system_state, Never, Rect, Renderer, View};
use std::io::{Read, Write};
use std::sync::{Arc, Mutex};

#[cfg(not(target_arch = "wasm32"))]
use portable_pty::{native_pty_system, CommandBuilder, PtySize};

#[derive(Clone, Default)]
struct TermSelection {
    // Absolute logical line index (0 = first history line), col.
    // Visible lines follow history lines: abs = history_len + visible_row.
    start: Option<(i32, u16)>,
    end: Option<(i32, u16)>,
    dragging: bool,
}

#[derive(Clone)]
struct PtySession {
    output_fallback: String,
    started: bool,
    cols: u16,
    rows: u16,
    #[allow(dead_code)]
    scrollback: usize,
    selection: TermSelection,
    #[allow(dead_code)]
    last_focus_reported: bool,
    focus_tracking_enabled: bool,
    synchronized_updates: bool,
    pending_output: Vec<u8>,
    sixel_images: Vec<(String, Vec<u8>, u32, u32, i32, u16, bool)>, // name,png,w,h,abs_row,col,scrolls_with_text
    sixel_scrolling_enabled: bool,
    content_scroll_accum: i32,
    mouse_button_down: bool,
    mouse_last_col: i32,
    mouse_last_row: i32,
    history_lines: Vec<String>,
    history_max: usize,
    visible_lines: Vec<String>,
    #[cfg(not(target_arch = "wasm32"))]
    parser: Option<Arc<Mutex<vt100::Parser>>>,
    #[cfg(not(target_arch = "wasm32"))]
    writer: Option<Arc<Mutex<Box<dyn Write + Send>>>>,
    #[cfg(not(target_arch = "wasm32"))]
    master: Option<Arc<Mutex<Box<dyn portable_pty::MasterPty + Send>>>>,
    #[cfg(not(target_arch = "wasm32"))]
    child: Option<Arc<Mutex<Box<dyn portable_pty::Child + Send>>>>,
}

impl Default for PtySession {
    fn default() -> Self {
        Self {
            output_fallback: String::new(),
            started: false,
            cols: 120,
            rows: 30,
            scrollback: 0,
            selection: TermSelection::default(),
            last_focus_reported: false,
            focus_tracking_enabled: false,
            synchronized_updates: false,
            pending_output: Vec::new(),
            sixel_images: Vec::new(),
            sixel_scrolling_enabled: true,
            content_scroll_accum: 0,
            mouse_button_down: false,
            mouse_last_col: -1,
            mouse_last_row: -1,
            history_lines: Vec::new(),
            history_max: 5000,
            visible_lines: Vec::new(),
            #[cfg(not(target_arch = "wasm32"))]
            parser: None,
            #[cfg(not(target_arch = "wasm32"))]
            writer: None,
            #[cfg(not(target_arch = "wasm32"))]
            master: None,
            #[cfg(not(target_arch = "wasm32"))]
            child: None,
        }
    }
}

/// Real PTY-backed terminal view (native) with VT100/ANSI screen model.
#[derive(Clone)]
pub struct PtyTerminal {
    pub state_id: u64,
    pub title: String,
    pub shell: String,
    pub is_focused: bool,
}

impl PtyTerminal {
    pub fn new(state_id: u64) -> Self {
        Self {
            state_id,
            title: "Terminal".into(),
            shell: std::env::var("SHELL").unwrap_or_else(|_| "sh".into()),
            is_focused: true,
        }
    }
    pub fn title(mut self, t: impl Into<String>) -> Self {
        self.title = t.into();
        self
    }
    pub fn shell(mut self, s: impl Into<String>) -> Self {
        self.shell = s.into();
        self
    }
    pub fn focused(mut self, focused: bool) -> Self {
        self.is_focused = focused;
        self
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn ensure_started(&self, cols: u16, rows: u16) {
        let sys = load_system_state();
        let started = sys
            .get_component_state::<PtySession>(self.state_id)
            .and_then(|a| a.read().ok().map(|g| g.started))
            .unwrap_or(false);
        if started {
            return;
        }

        let pty_system = native_pty_system();
        let pair = match pty_system.openpty(PtySize {
            rows,
            cols,
            pixel_width: 0,
            pixel_height: 0,
        }) {
            Ok(p) => p,
            Err(e) => {
                update_system_state(|s| {
                    let mut ns = s.clone();
                    let mut st = PtySession::default();
                    st.started = true;
                    st.output_fallback = format!("Failed to open PTY: {e}\n");
                    ns.set_component_state(self.state_id, st);
                    ns
                });
                return;
            }
        };
        let mut cmd = CommandBuilder::new(&self.shell);
        cmd.env("TERM", "xterm-256color");
        cmd.env("COLORTERM", "truecolor");
        let child = match pair.slave.spawn_command(cmd) {
            Ok(c) => c,
            Err(e) => {
                update_system_state(|s| {
                    let mut ns = s.clone();
                    let mut st = PtySession::default();
                    st.started = true;
                    st.output_fallback = format!("Failed to spawn shell: {e}\n");
                    ns.set_component_state(self.state_id, st);
                    ns
                });
                return;
            }
        };
        drop(pair.slave);
        let reader = match pair.master.try_clone_reader() {
            Ok(r) => r,
            Err(e) => {
                update_system_state(|s| {
                    let mut ns = s.clone();
                    let mut st = PtySession::default();
                    st.started = true;
                    st.output_fallback = format!("Failed to clone PTY reader: {e}\n");
                    ns.set_component_state(self.state_id, st);
                    ns
                });
                return;
            }
        };
        let writer = match pair.master.take_writer() {
            Ok(w) => w,
            Err(e) => {
                update_system_state(|s| {
                    let mut ns = s.clone();
                    let mut st = PtySession::default();
                    st.started = true;
                    st.output_fallback = format!("Failed to take PTY writer: {e}\n");
                    ns.set_component_state(self.state_id, st);
                    ns
                });
                return;
            }
        };

        let parser = Arc::new(Mutex::new(vt100::Parser::new(rows, cols, 5000)));
        let parser_for_thread = parser.clone();
        let writer_for_thread = Arc::new(Mutex::new(writer));
        let writer_main = writer_for_thread.clone();
        let state_id = self.state_id;
        std::thread::spawn(move || {
            let mut reader = reader;
            let mut buf = [0u8; 8192];
            let mut pending: Vec<u8> = Vec::new();
            let mut sync_updates = false;
            loop {
                match reader.read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) => {
                        pending.extend_from_slice(&buf[..n]);
                        // DEC private mode toggles (focus 1004, synchronized updates 2026)
                        let s = String::from_utf8_lossy(&pending).to_string();
                        let mut focus_enabled: Option<bool> = None;
                        if s.contains("\x1b[?1004h") {
                            focus_enabled = Some(true);
                        }
                        if s.contains("\x1b[?1004l") {
                            focus_enabled = Some(false);
                        }
                        if s.contains("\x1b[?2026h") {
                            sync_updates = true;
                        }
                        if s.contains("\x1b[?2026l") {
                            sync_updates = false;
                        }
                        let mut sixel_scroll: Option<bool> = None;
                        if s.contains("\x1b[?80h") {
                            sixel_scroll = Some(true);
                        }
                        if s.contains("\x1b[?80l") {
                            sixel_scroll = Some(false);
                        }

                        // OSC 52 clipboard set/query and OSC 10/11/12 color queries (basic responses).
                        handle_osc52(&pending);
                        handle_osc_queries(&pending, &writer_for_thread);
                        handle_csi_queries(&pending, &writer_for_thread, &parser_for_thread);

                        // Strip DCS sixel/graphics sequences (ESC P ... ESC \) to avoid garbage.
                        let (filtered, had_dcs, sixel_imgs) = extract_and_decode_sixel(&pending);

                        // Synchronized updates: buffer until disabled.
                        if sync_updates {
                            // keep buffering but still allow parser to see nothing until end; just store.
                            update_system_state(|s| {
                                let mut ns = s.clone();
                                let mut st = ns
                                    .get_component_state::<PtySession>(state_id)
                                    .and_then(|a| a.read().ok().map(|g| g.clone()))
                                    .unwrap_or_default();
                                st.started = true;
                                st.synchronized_updates = true;
                                st.pending_output = pending.clone();
                                if let Some(v) = focus_enabled {
                                    st.focus_tracking_enabled = v;
                                }
                                if let Some(v) = sixel_scroll {
                                    st.sixel_scrolling_enabled = v;
                                }
                                ns.set_component_state(state_id, st);
                                ns
                            });
                            continue;
                        }

                        let to_process = if had_dcs {
                            filtered.clone()
                        } else {
                            pending.clone()
                        };
                        // Snapshot for scroll-drift estimation and history capture.
                        let (pre_row, pre_scrollback, _screen_rows, pre_top_lines) =
                            parser_for_thread
                                .lock()
                                .ok()
                                .map(|p| {
                                    let sc = p.screen();
                                    let rows_n = sc.size().0;
                                    let cols_n = sc.size().1;
                                    let mut lines = Vec::new();
                                    for r in 0..rows_n {
                                        let mut line = String::new();
                                        let mut c = 0u16;
                                        while c < cols_n {
                                            if let Some(cell) = sc.cell(r, c) {
                                                let t = cell.contents();
                                                if t.is_empty() {
                                                    line.push(' ');
                                                } else {
                                                    line.push_str(&t);
                                                }
                                                let w = if cell.is_wide() { 2u16 } else { 1u16 };
                                                c += w.max(1);
                                            } else {
                                                line.push(' ');
                                                c += 1;
                                            }
                                        }
                                        lines.push(line.trim_end().to_string());
                                    }
                                    (
                                        sc.cursor_position().0 as i32,
                                        sc.scrollback() as i32,
                                        rows_n as i32,
                                        lines,
                                    )
                                })
                                .unwrap_or((0, 0, 24, Vec::new()));
                        if let Ok(mut p) = parser_for_thread.lock() {
                            p.process(&to_process);
                        }
                        let (post_row, post_scrollback) = parser_for_thread
                            .lock()
                            .ok()
                            .map(|p| {
                                let sc = p.screen();
                                (sc.cursor_position().0 as i32, sc.scrollback() as i32)
                            })
                            .unwrap_or((pre_row, pre_scrollback));
                        let newline_count =
                            to_process.iter().filter(|&&b| b == b'\n').count() as i32;
                        let row_delta = post_row - pre_row;
                        let estimated_scroll = if post_scrollback == pre_scrollback {
                            (newline_count - row_delta).max(0)
                        } else {
                            0
                        };
                        if estimated_scroll > 0 {
                            update_system_state(|s| {
                                let mut ns = s.clone();
                                let mut st = ns
                                    .get_component_state::<PtySession>(state_id)
                                    .and_then(|a| a.read().ok().map(|g| g.clone()))
                                    .unwrap_or_default();
                                st.content_scroll_accum += estimated_scroll;
                                let take = (estimated_scroll as usize).min(pre_top_lines.len());
                                for line in pre_top_lines.iter().take(take) {
                                    st.history_lines.push(line.clone());
                                }
                                if st.history_lines.len() > st.history_max {
                                    let drain = st.history_lines.len() - st.history_max;
                                    st.history_lines.drain(0..drain);
                                    let d = drain as i32;
                                    if let Some((abs, c)) = st.selection.start {
                                        st.selection.start = Some((abs - d, c));
                                    }
                                    if let Some((abs, c)) = st.selection.end {
                                        st.selection.end = Some((abs - d, c));
                                    }
                                }
                                ns.set_component_state(state_id, st);
                                ns
                            });
                        }
                        if !sixel_imgs.is_empty() {
                            let (cur_row, cur_col, cur_scrollback, sixel_scroll_enabled) = {
                                let sys2 = load_system_state();
                                let sess2 = sys2
                                    .get_component_state::<PtySession>(state_id)
                                    .and_then(|a| a.read().ok().map(|g| g.clone()))
                                    .unwrap_or_default();
                                let (r, c, sb) = parser_for_thread
                                    .lock()
                                    .ok()
                                    .map(|p| {
                                        let sc = p.screen();
                                        (
                                            sc.cursor_position().0,
                                            sc.cursor_position().1,
                                            sc.scrollback() as i32,
                                        )
                                    })
                                    .unwrap_or((0, 0, 0));
                                (r, c, sb, sess2.sixel_scrolling_enabled)
                            };
                            update_system_state(|s| {
                                let mut ns = s.clone();
                                let mut st = ns
                                    .get_component_state::<PtySession>(state_id)
                                    .and_then(|a| a.read().ok().map(|g| g.clone()))
                                    .unwrap_or_default();
                                for img in &sixel_imgs {
                                    // Device-mode semantics:
                                    // DEC 80h (sixel scrolling enabled): image scrolls with text flow.
                                    // DEC 80l: image is fixed at cursor/screen position (no text-flow scroll).
                                    let abs_row = if sixel_scroll_enabled {
                                        cur_row as i32 - cur_scrollback
                                    } else {
                                        cur_row as i32
                                    };
                                    st.sixel_images.push((
                                        img.name.clone(),
                                        img.png.clone(),
                                        img.px_w,
                                        img.px_h,
                                        abs_row,
                                        cur_col,
                                        sixel_scroll_enabled,
                                    ));
                                }
                                if st.sixel_images.len() > 12 {
                                    let d = st.sixel_images.len() - 12;
                                    st.sixel_images.drain(0..d);
                                }
                                ns.set_component_state(state_id, st);
                                ns
                            });
                            if let Ok(mut p) = parser_for_thread.lock() {
                                if sixel_scroll_enabled {
                                    let max_h =
                                        sixel_imgs.iter().map(|i| i.px_h).max().unwrap_or(0);
                                    let rows_to_advance =
                                        ((max_h as f32 / 16.0).ceil() as usize).max(1);
                                    let mut nl = String::new();
                                    for _ in 0..rows_to_advance {
                                        nl.push_str("\r\n");
                                    }
                                    p.process(nl.as_bytes());
                                } else {
                                    p.process(b"[sixel]\r");
                                }
                            }
                        } else if had_dcs {
                            if let Ok(mut p) = parser_for_thread.lock() {
                                p.process(b"[graphics]\n");
                            }
                        }
                        pending.clear();
                        update_system_state(|s| {
                            let mut ns = s.clone();
                            let mut st = ns
                                .get_component_state::<PtySession>(state_id)
                                .and_then(|a| a.read().ok().map(|g| g.clone()))
                                .unwrap_or_default();
                            st.started = true;
                            st.synchronized_updates = false;
                            st.pending_output.clear();
                            if let Some(v) = focus_enabled {
                                st.focus_tracking_enabled = v;
                            }
                            if let Some(v) = sixel_scroll {
                                st.sixel_scrolling_enabled = v;
                            }
                            ns.set_component_state(state_id, st);
                            ns
                        });
                    }
                    Err(_) => break,
                }
            }
        });

        update_system_state(|s| {
            let mut ns = s.clone();
            let mut st = PtySession::default();
            st.started = true;
            st.cols = cols;
            st.rows = rows;
            st.parser = Some(parser.clone());
            st.writer = Some(writer_main.clone());
            st.master = Some(Arc::new(Mutex::new(pair.master)));
            st.child = Some(Arc::new(Mutex::new(child)));
            ns.set_component_state(self.state_id, st);
            ns
        });
    }

    #[cfg(target_arch = "wasm32")]
    fn ensure_started(&self, _cols: u16, _rows: u16) {}

    #[cfg(not(target_arch = "wasm32"))]
    fn maybe_resize(&self, cols: u16, rows: u16) {
        let sys = load_system_state();
        let Some(sess) = sys
            .get_component_state::<PtySession>(self.state_id)
            .and_then(|a| a.read().ok().map(|g| g.clone()))
        else {
            return;
        };
        if !sess.started || (sess.cols == cols && sess.rows == rows) {
            return;
        }
        if let Some(parser) = &sess.parser {
            if let Ok(mut p) = parser.lock() {
                p.set_size(rows, cols);
            }
        }
        if let Some(master) = &sess.master {
            if let Ok(m) = master.lock() {
                let _ = m.resize(PtySize {
                    rows,
                    cols,
                    pixel_width: 0,
                    pixel_height: 0,
                });
            }
        }
        update_system_state(|s| {
            let mut ns = s.clone();
            let mut st = ns
                .get_component_state::<PtySession>(self.state_id)
                .and_then(|a| a.read().ok().map(|g| g.clone()))
                .unwrap_or_default();
            // Reflow/resize: logical-line selection/history survives reflow; rewrap history buffer.
            let max_col = cols.saturating_sub(1);
            let max_row = rows.saturating_sub(1);
            let old_cols = st.cols;
            if st.cols != cols && !st.history_lines.is_empty() {
                let (rewrapped, index_map) = rewrap_history_with_map(&st.history_lines, cols);
                // Remap selection abs indices through the rewrap map.
                let remap = |abs: i32, map: &Vec<i32>| -> i32 {
                    if abs < 0 {
                        return abs;
                    }
                    let idx = abs as usize;
                    if idx < map.len() {
                        map[idx]
                    } else {
                        *map.last().unwrap_or(&abs) + (abs - (map.len() as i32 - 1)).max(0)
                    }
                };
                if let Some((abs, c)) = st.selection.start {
                    let c2 = if old_cols > 0 && cols > 0 {
                        ((c as u32 * cols as u32) / old_cols as u32) as u16
                    } else {
                        c
                    };
                    st.selection.start = Some((remap(abs, &index_map), c2.min(max_col)));
                }
                if let Some((abs, c)) = st.selection.end {
                    let c2 = if old_cols > 0 && cols > 0 {
                        ((c as u32 * cols as u32) / old_cols as u32) as u16
                    } else {
                        c
                    };
                    st.selection.end = Some((remap(abs, &index_map), c2.min(max_col)));
                }
                st.history_lines = rewrapped;
            } else {
                if let Some((abs, c)) = st.selection.start {
                    st.selection.start = Some((abs, c.min(max_col)));
                }
                if let Some((abs, c)) = st.selection.end {
                    st.selection.end = Some((abs, c.min(max_col)));
                }
            }
            if st.cols != cols || st.rows != rows {
                st.selection.dragging = false;
                for img in st.sixel_images.iter_mut() {
                    img.5 = img.5.min(max_col); // col
                    if !img.6 {
                        img.4 = img.4.clamp(0, max_row as i32);
                    }
                }
            }
            st.cols = cols;
            st.rows = rows;
            ns.set_component_state(self.state_id, st);
            ns
        });
    }

    #[cfg(target_arch = "wasm32")]
    fn maybe_resize(&self, _cols: u16, _rows: u16) {}
}

fn vt_color_to_rgba(c: vt100::Color, default: [f32; 4]) -> [f32; 4] {
    match c {
        vt100::Color::Default => default,
        vt100::Color::Idx(i) => {
            let (r, g, b) = match i {
                0 => (0, 0, 0),
                1 => (205, 49, 49),
                2 => (13, 188, 121),
                3 => (229, 229, 16),
                4 => (36, 114, 200),
                5 => (188, 63, 188),
                6 => (17, 168, 205),
                7 => (229, 229, 229),
                8 => (102, 102, 102),
                9 => (241, 76, 76),
                10 => (35, 209, 139),
                11 => (245, 245, 67),
                12 => (59, 142, 234),
                13 => (214, 112, 214),
                14 => (41, 184, 219),
                15 => (255, 255, 255),
                _ => (200, 200, 200),
            };
            [r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, 1.0]
        }
        vt100::Color::Rgb(r, g, b) => [r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, 1.0],
    }
}

impl View for PtyTerminal {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "PtyTerminal");
        renderer.register_a11y("terminal", &self.title);

        let char_w = 7.2_f32;
        let line_h = 16.0_f32;
        let header_h = 28.0_f32;
        let content = Rect {
            x: rect.x + 8.0,
            y: rect.y + header_h + 6.0,
            width: rect.width - 16.0,
            height: rect.height - header_h - 14.0,
        };
        let cols = ((content.width / char_w).floor().max(10.0) as u16).min(400);
        let rows = ((content.height / line_h).floor().max(4.0) as u16).min(200);

        self.ensure_started(cols, rows);
        self.maybe_resize(cols, rows);

        let sys = load_system_state();
        let mut st = sys
            .get_component_state::<PtySession>(self.state_id)
            .and_then(|a| a.read().ok().map(|g| g.clone()))
            .unwrap_or_default();
        // Focus in/out reporting (DEC 1004 style CSI I / CSI O) on transitions.
        #[cfg(not(target_arch = "wasm32"))]
        if st.started && st.focus_tracking_enabled && st.last_focus_reported != self.is_focused {
            if let Some(w) = &st.writer {
                if let Ok(mut w) = w.lock() {
                    let _ = w.write_all(if self.is_focused {
                        b"\x1b[I"
                    } else {
                        b"\x1b[O"
                    });
                    let _ = w.flush();
                }
            }
            st.last_focus_reported = self.is_focused;
            let fid = self.state_id;
            let fv = self.is_focused;
            update_system_state(move |s| {
                let mut ns = s.clone();
                let mut st2 = ns
                    .get_component_state::<PtySession>(fid)
                    .and_then(|a| a.read().ok().map(|g| g.clone()))
                    .unwrap_or_default();
                st2.last_focus_reported = fv;
                ns.set_component_state(fid, st2);
                ns
            });
        }

        renderer.fill_rounded_rect(rect, 6.0, [0.05, 0.06, 0.08, 1.0]);
        renderer.stroke_rect(
            rect,
            if self.is_focused {
                theme::accent()
            } else {
                theme::border()
            },
            if self.is_focused { 2.0 } else { 1.0 },
        );
        let header = Rect {
            x: rect.x,
            y: rect.y,
            width: rect.width,
            height: header_h,
        };
        renderer.fill_rect(header, [0.10, 0.12, 0.16, 1.0]);
        let title = {
            #[cfg(not(target_arch = "wasm32"))]
            {
                st.parser
                    .as_ref()
                    .and_then(|p| {
                        p.lock().ok().map(|p| {
                            let t = p.screen().title();
                            if t.is_empty() {
                                self.title.clone()
                            } else {
                                t.to_string()
                            }
                        })
                    })
                    .unwrap_or_else(|| self.title.clone())
            }
            #[cfg(target_arch = "wasm32")]
            {
                self.title.clone()
            }
        };
        renderer.draw_text_raw(
            &format!("{} ({}x{})", title, st.cols, st.rows),
            rect.x + 10.0,
            rect.y + 18.0,
            12.0,
            theme::text(),
        );
        renderer.push_clip_rect(content);

        #[cfg(not(target_arch = "wasm32"))]
        if let Some(parser) = &st.parser {
            if let Ok(p) = parser.lock() {
                let screen = p.screen();
                let (cur_row, cur_col) = screen.cursor_position();
                let scrollback = screen.scrollback() as i32;
                // render visible rows
                for row in 0..rows {
                    let y = content.y + (row as f32) * line_h;
                    let mut col: u16 = 0;
                    while col < cols {
                        let cell = screen.cell(row, col);
                        let Some(cell) = cell else {
                            col += 1;
                            continue;
                        };
                        let mut text = cell.contents().to_string();
                        if text.is_empty() {
                            text = " ".into();
                        }
                        let wide = cell.is_wide();
                        let width = if wide { 2u16 } else { 1u16 };
                        if cell.is_wide_continuation() {
                            col += 1;
                            continue;
                        }
                        let fg = vt_color_to_rgba(cell.fgcolor(), [0.80, 0.86, 0.82, 1.0]);
                        let bg = vt_color_to_rgba(cell.bgcolor(), [0.05, 0.06, 0.08, 1.0]);
                        let mut fg = fg;
                        let mut bg = bg;
                        if cell.inverse() {
                            std::mem::swap(&mut fg, &mut bg);
                        }
                        let x = content.x + (col as f32) * char_w;
                        if bg[0] != 0.05 || bg[1] != 0.06 || bg[2] != 0.08 {
                            renderer.fill_rect(
                                Rect {
                                    x,
                                    y,
                                    width: char_w * width as f32,
                                    height: line_h,
                                },
                                bg,
                            );
                        }
                        // selection highlight
                        let abs_line = st.history_lines.len() as i32 + row as i32 - scrollback;
                        let in_sel = selection_contains(&st.selection, abs_line, col);
                        if in_sel {
                            renderer.fill_rect(
                                Rect {
                                    x,
                                    y,
                                    width: char_w * width as f32,
                                    height: line_h,
                                },
                                [0.25, 0.45, 0.9, 0.35],
                            );
                        }
                        if text != " " {
                            renderer.draw_text_raw(&text, x, y, 12.0, fg);
                        }
                        col += width as u16;
                    }
                    // cursor
                    if self.is_focused && row == cur_row {
                        let x = content.x + (cur_col as f32) * char_w;
                        renderer.fill_rect(
                            Rect {
                                x,
                                y,
                                width: char_w.max(2.0),
                                height: line_h,
                            },
                            [0.9, 0.9, 0.9, 0.35],
                        );
                    }
                }
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        if st.parser.is_none() {
            renderer.draw_text_raw(
                &st.output_fallback,
                content.x,
                content.y,
                12.0,
                [0.8, 0.8, 0.8, 1.0],
            );
        }

        renderer.pop_clip_rect();

        // Render decoded sixel/graphics images (real image rendering path).
        if !st.sixel_images.is_empty() {
            #[cfg(not(target_arch = "wasm32"))]
            let current_scrollback = st
                .parser
                .as_ref()
                .and_then(|p| p.lock().ok().map(|p| p.screen().scrollback() as i32))
                .unwrap_or(0);
            #[cfg(target_arch = "wasm32")]
            let current_scrollback = 0i32;
            for (name, png_bytes, pw, ph, anchor_row, col, scrolls_with_text) in
                st.sixel_images.iter().rev().take(4)
            {
                let w = (*pw as f32).min(content.width).max(32.0);
                let h = (*ph as f32).min(content.height / 2.0).max(16.0);
                let x = content.x + (*col as f32 * char_w);
                let y = if *scrolls_with_text {
                    // DEC 80h: scrolls with text flow; compensate for user scrollback and content scroll drift.
                    content.y
                        + ((*anchor_row + current_scrollback - st.content_scroll_accum) as f32
                            * line_h)
                } else {
                    // DEC 80l: fixed screen position (device-mode semantics).
                    content.y + (*anchor_row as f32 * line_h)
                };
                // Skip images fully outside viewport (scroll placement semantics)
                if y + h < content.y || y > content.y + content.height {
                    continue;
                }
                let img_rect = Rect {
                    x: x.clamp(content.x, (content.x + content.width - 1.0).max(content.x)),
                    y,
                    width: w.min((content.x + content.width - x).max(1.0)),
                    height: h,
                };
                renderer.load_image(name, png_bytes);
                renderer.draw_image(name, img_rect);
                renderer.stroke_rect(img_rect, theme::border(), 1.0);
            }
        }

        // Selection / scrollback interactions
        let state_id = self.state_id;
        let content_rect = content;
        let char_w_c = char_w;
        let line_h_c = line_h;
        renderer.register_handler(
            "pointerwheel",
            Arc::new(move |event| {
                if let cvkg_core::Event::PointerWheel { x, y, delta_y, .. } = event {
                    let sys = load_system_state();
                    let Some(sess) = sys
                        .get_component_state::<PtySession>(state_id)
                        .and_then(|a| a.read().ok().map(|g| g.clone()))
                    else {
                        return;
                    };
                    #[cfg(not(target_arch = "wasm32"))]
                    if let Some(parser) = &sess.parser {
                        let (mode, enc) = {
                            let p = parser.lock().unwrap();
                            (
                                p.screen().mouse_protocol_mode(),
                                p.screen().mouse_protocol_encoding(),
                            )
                        };
                        if mode != vt100::MouseProtocolMode::None {
                            let col = (((x - content_rect.x) / char_w_c).floor() as i32 + 1).max(1);
                            let row = (((y - content_rect.y) / line_h_c).floor() as i32 + 1).max(1);
                            let btn = if delta_y < 0.0 { 64 } else { 65 };
                            let seq = encode_mouse(enc, btn, col, row, false);
                            if let Some(w) = &sess.writer {
                                if let Ok(mut w) = w.lock() {
                                    let _ = w.write_all(seq.as_bytes());
                                    let _ = w.flush();
                                }
                            }
                            return;
                        }
                        if let Ok(mut p) = parser.lock() {
                            let current = p.screen().scrollback();
                            let next = (current as i32 + (delta_y as i32)).max(0) as usize;
                            p.set_scrollback(next);
                        }
                    }
                }
            }),
        );

        renderer.register_handler(
            "pointerdown",
            Arc::new(move |event| {
                if let cvkg_core::Event::PointerDown { x, y, .. } = event {
                    if !content_rect.contains(x, y) {
                        return;
                    }
                    let sys = load_system_state();
                    let Some(sess) = sys
                        .get_component_state::<PtySession>(state_id)
                        .and_then(|a| a.read().ok().map(|g| g.clone()))
                    else {
                        return;
                    };
                    #[cfg(not(target_arch = "wasm32"))]
                    let mouse_mode = sess
                        .parser
                        .as_ref()
                        .and_then(|p| {
                            p.lock().ok().map(|p| {
                                p.screen().mouse_protocol_mode() != vt100::MouseProtocolMode::None
                            })
                        })
                        .unwrap_or(false);
                    #[cfg(target_arch = "wasm32")]
                    let mouse_mode = false;
                    if mouse_mode {
                        return;
                    }
                    let col = ((x - content_rect.x) / char_w_c).floor().max(0.0) as u16;
                    let row = ((y - content_rect.y) / line_h_c).floor().max(0.0) as u16;
                    #[cfg(not(target_arch = "wasm32"))]
                    let scrollback = sess
                        .parser
                        .as_ref()
                        .and_then(|p| p.lock().ok().map(|p| p.screen().scrollback() as i32))
                        .unwrap_or(0);
                    #[cfg(target_arch = "wasm32")]
                    let scrollback = 0i32;
                    let abs_line = sess.history_lines.len() as i32 + row as i32 - scrollback;
                    update_system_state(|s| {
                        let mut ns = s.clone();
                        let mut st = ns
                            .get_component_state::<PtySession>(state_id)
                            .and_then(|a| a.read().ok().map(|g| g.clone()))
                            .unwrap_or_default();
                        st.selection.start = Some((abs_line, col));
                        st.selection.end = Some((abs_line, col));
                        st.selection.dragging = true;
                        ns.set_component_state(state_id, st);
                        ns
                    });
                }
            }),
        );
        renderer.register_handler(
            "pointermove",
            Arc::new(move |event| {
                if let cvkg_core::Event::PointerMove { x, y, .. } = event {
                    let sys = load_system_state();
                    let Some(sess) = sys
                        .get_component_state::<PtySession>(state_id)
                        .and_then(|a| a.read().ok().map(|g| g.clone()))
                    else {
                        return;
                    };
                    if !sess.selection.dragging {
                        return;
                    }
                    #[cfg(not(target_arch = "wasm32"))]
                    let mouse_mode = sess
                        .parser
                        .as_ref()
                        .and_then(|p| {
                            p.lock().ok().map(|p| {
                                p.screen().mouse_protocol_mode() != vt100::MouseProtocolMode::None
                            })
                        })
                        .unwrap_or(false);
                    #[cfg(target_arch = "wasm32")]
                    let mouse_mode = false;
                    if mouse_mode {
                        return;
                    }
                    let col = ((x - content_rect.x) / char_w_c).floor().max(0.0) as u16;
                    let row = ((y - content_rect.y) / line_h_c).floor().max(0.0) as u16;
                    #[cfg(not(target_arch = "wasm32"))]
                    let scrollback = sess
                        .parser
                        .as_ref()
                        .and_then(|p| p.lock().ok().map(|p| p.screen().scrollback() as i32))
                        .unwrap_or(0);
                    #[cfg(target_arch = "wasm32")]
                    let scrollback = 0i32;
                    let abs_line = sess.history_lines.len() as i32 + row as i32 - scrollback;
                    update_system_state(|s| {
                        let mut ns = s.clone();
                        let mut st = ns
                            .get_component_state::<PtySession>(state_id)
                            .and_then(|a| a.read().ok().map(|g| g.clone()))
                            .unwrap_or_default();
                        st.selection.end = Some((abs_line, col));
                        ns.set_component_state(state_id, st);
                        ns
                    });
                }
            }),
        );
        renderer.register_handler(
            "pointerup",
            Arc::new(move |_event| {
                update_system_state(|s| {
                    let mut ns = s.clone();
                    let mut st = ns
                        .get_component_state::<PtySession>(state_id)
                        .and_then(|a| a.read().ok().map(|g| g.clone()))
                        .unwrap_or_default();
                    st.selection.dragging = false;
                    if st.selection.start == st.selection.end {
                        st.selection.start = None;
                        st.selection.end = None;
                    }
                    ns.set_component_state(state_id, st);
                    ns
                });
            }),
        );

        // Copy selection
        renderer.register_handler(
            "copy",
            Arc::new(move |_event| {
                let sys = load_system_state();
                let Some(sess) = sys
                    .get_component_state::<PtySession>(state_id)
                    .and_then(|a| a.read().ok().map(|g| g.clone()))
                else {
                    return;
                };
                #[cfg(not(target_arch = "wasm32"))]
                if let Some(parser) = &sess.parser {
                    if let Ok(p) = parser.lock() {
                        let sc = p.screen();
                        let rows_n = sc.size().0;
                        let cols_n = sc.size().1;
                        let mut visible: Vec<String> = Vec::new();
                        for r in 0..rows_n {
                            let mut line = String::new();
                            let mut c = 0u16;
                            while c < cols_n {
                                if let Some(cell) = sc.cell(r, c) {
                                    let t = cell.contents();
                                    if t.is_empty() {
                                        line.push(' ');
                                    } else {
                                        line.push_str(&t);
                                    }
                                    let w = if cell.is_wide() { 2u16 } else { 1u16 };
                                    c += w.max(1);
                                } else {
                                    line.push(' ');
                                    c += 1;
                                }
                            }
                            visible.push(line.trim_end().to_string());
                        }
                        let text = selected_text(&sess.selection, &sess.history_lines, &visible);
                        if !text.is_empty() {
                            if let Ok(mut cb) = arboard::Clipboard::new() {
                                let _ = cb.set_text(text);
                            }
                        }
                    }
                }
            }),
        );

        // Mouse reporting (SGR/default) when terminal app enables mouse mode; otherwise selection is handled above.
        let state_id_mouse = self.state_id;
        let content_rect_mouse = content;
        let char_w_m = char_w;
        let line_h_m = line_h;
        renderer.register_handler(
            "pointerdown",
            Arc::new(move |event| {
                if let cvkg_core::Event::PointerDown { x, y, button, .. } = event {
                    let sys = load_system_state();
                    let Some(sess) = sys
                        .get_component_state::<PtySession>(state_id_mouse)
                        .and_then(|a| a.read().ok().map(|g| g.clone()))
                    else {
                        return;
                    };
                    #[cfg(not(target_arch = "wasm32"))]
                    if let Some(parser) = &sess.parser {
                        let (mode, enc) = {
                            let p = parser.lock().unwrap();
                            (
                                p.screen().mouse_protocol_mode(),
                                p.screen().mouse_protocol_encoding(),
                            )
                        };
                        if mode != vt100::MouseProtocolMode::None {
                            let col =
                                (((x - content_rect_mouse.x) / char_w_m).floor() as i32 + 1).max(1);
                            let row =
                                (((y - content_rect_mouse.y) / line_h_m).floor() as i32 + 1).max(1);
                            let bname = format!("{:?}", button);
                            let b = if bname.contains("Middle") {
                                1
                            } else if bname.contains("Right") {
                                2
                            } else {
                                0
                            };
                            let seq = encode_mouse(enc, b, col, row, false);
                            if let Some(w) = &sess.writer {
                                if let Ok(mut w) = w.lock() {
                                    let _ = w.write_all(seq.as_bytes());
                                    let _ = w.flush();
                                }
                            }
                            update_system_state(|s| {
                                let mut ns = s.clone();
                                let mut st = ns
                                    .get_component_state::<PtySession>(state_id_mouse)
                                    .and_then(|a| a.read().ok().map(|g| g.clone()))
                                    .unwrap_or_default();
                                st.mouse_button_down = true;
                                st.mouse_last_col = col;
                                st.mouse_last_row = row;
                                ns.set_component_state(state_id_mouse, st);
                                ns
                            });
                        }
                    }
                }
            }),
        );
        renderer.register_handler(
            "pointerup",
            Arc::new(move |event| {
                if let cvkg_core::Event::PointerUp { x, y, button, .. } = event {
                    let sys = load_system_state();
                    let Some(sess) = sys
                        .get_component_state::<PtySession>(state_id_mouse)
                        .and_then(|a| a.read().ok().map(|g| g.clone()))
                    else {
                        return;
                    };
                    #[cfg(not(target_arch = "wasm32"))]
                    if let Some(parser) = &sess.parser {
                        let (mode, enc) = {
                            let p = parser.lock().unwrap();
                            (
                                p.screen().mouse_protocol_mode(),
                                p.screen().mouse_protocol_encoding(),
                            )
                        };
                        if mode != vt100::MouseProtocolMode::None {
                            let col =
                                (((x - content_rect_mouse.x) / char_w_m).floor() as i32 + 1).max(1);
                            let row =
                                (((y - content_rect_mouse.y) / line_h_m).floor() as i32 + 1).max(1);
                            let bname = format!("{:?}", button);
                            let b = if bname.contains("Middle") {
                                1
                            } else if bname.contains("Right") {
                                2
                            } else {
                                0
                            };
                            let seq = encode_mouse(enc, b, col, row, true);
                            if let Some(w) = &sess.writer {
                                if let Ok(mut w) = w.lock() {
                                    let _ = w.write_all(seq.as_bytes());
                                    let _ = w.flush();
                                }
                            }
                            update_system_state(|s| {
                                let mut ns = s.clone();
                                let mut st = ns
                                    .get_component_state::<PtySession>(state_id_mouse)
                                    .and_then(|a| a.read().ok().map(|g| g.clone()))
                                    .unwrap_or_default();
                                st.mouse_button_down = false;
                                st.mouse_last_col = col;
                                st.mouse_last_row = row;
                                ns.set_component_state(state_id_mouse, st);
                                ns
                            });
                        }
                    }
                }
            }),
        );
        renderer.register_handler(
            "pointermove",
            Arc::new(move |event| {
                if let cvkg_core::Event::PointerMove { x, y, .. } = event {
                    let sys = load_system_state();
                    let Some(sess) = sys
                        .get_component_state::<PtySession>(state_id_mouse)
                        .and_then(|a| a.read().ok().map(|g| g.clone()))
                    else {
                        return;
                    };
                    #[cfg(not(target_arch = "wasm32"))]
                    if let Some(parser) = &sess.parser {
                        let (mode, enc) = {
                            let p = parser.lock().unwrap();
                            (
                                p.screen().mouse_protocol_mode(),
                                p.screen().mouse_protocol_encoding(),
                            )
                        };
                        let report = match mode {
                            vt100::MouseProtocolMode::None
                            | vt100::MouseProtocolMode::Press
                            | vt100::MouseProtocolMode::PressRelease => false,
                            // ButtonMotion/AnyMotion and others
                            _ => {
                                // AnyMotion reports all motion; button-motion modes report only while pressed.
                                let any_motion =
                                    format!("{:?}", mode).to_lowercase().contains("any");
                                any_motion || sess.mouse_button_down
                            }
                        };
                        if report && content_rect_mouse.contains(x, y) {
                            let col =
                                (((x - content_rect_mouse.x) / char_w_m).floor() as i32 + 1).max(1);
                            let row =
                                (((y - content_rect_mouse.y) / line_h_m).floor() as i32 + 1).max(1);
                            if col == sess.mouse_last_col && row == sess.mouse_last_row {
                                return;
                            }
                            // motion: if button down report drag (button 0 + motion bit), else motion-no-button (32+3)
                            let base = if sess.mouse_button_down { 32 } else { 35 }; // 32 adds motion flag; +3 indicates no button in SGR motion
                            let seq = encode_mouse(enc, base, col, row, false);
                            if let Some(w) = &sess.writer {
                                if let Ok(mut w) = w.lock() {
                                    let _ = w.write_all(seq.as_bytes());
                                    let _ = w.flush();
                                }
                            }
                            update_system_state(|s| {
                                let mut ns = s.clone();
                                let mut st = ns
                                    .get_component_state::<PtySession>(state_id_mouse)
                                    .and_then(|a| a.read().ok().map(|g| g.clone()))
                                    .unwrap_or_default();
                                st.mouse_last_col = col;
                                st.mouse_last_row = row;
                                ns.set_component_state(state_id_mouse, st);
                                ns
                            });
                        }
                    }
                }
            }),
        );

        // Key input -> PTY writer (terminal escape sequences, mode-aware)
        let state_id_k = self.state_id;
        let is_focused = self.is_focused;
        renderer.register_handler(
            "keydown",
            Arc::new(move |event| {
                let spotlight_open = cvkg_core::load_system_state()
                    .get_component_state::<bool>(0x5E1EC7_02E4_u64)
                    .and_then(|v| v.read().ok().map(|g| *g))
                    .unwrap_or(false);
                if spotlight_open {
                    return;
                }
                if !is_focused {
                    return;
                }
                if let cvkg_core::Event::KeyDown { key, modifiers } = event {
                    let sys = load_system_state();
                    let Some(sess) = sys
                        .get_component_state::<PtySession>(state_id_k)
                        .and_then(|a| a.read().ok().map(|g| g.clone()))
                    else {
                        return;
                    };
                    #[cfg(not(target_arch = "wasm32"))]
                    let app_cursor = sess
                        .parser
                        .as_ref()
                        .and_then(|p| p.lock().ok().map(|p| p.screen().application_cursor()))
                        .unwrap_or(false);
                    #[cfg(target_arch = "wasm32")]
                    let app_cursor = false;
                    let bytes: Option<Vec<u8>> = match key.as_str() {
                        "Enter" | "Return" => Some(b"\r".to_vec()),
                        "Backspace" | "Back" => Some(vec![0x7f]),
                        "Tab" if modifiers.shift => Some(b"\x1b[Z".to_vec()),
                        "Tab" => Some(b"\t".to_vec()),
                        "Escape" => Some(vec![0x1b]),
                        "Space" => Some(b" ".to_vec()),
                        "ArrowUp" => Some(if app_cursor {
                            b"\x1bOA".to_vec()
                        } else {
                            b"\x1b[A".to_vec()
                        }),
                        "ArrowDown" => Some(if app_cursor {
                            b"\x1bOB".to_vec()
                        } else {
                            b"\x1b[B".to_vec()
                        }),
                        "ArrowRight" => Some(if app_cursor {
                            b"\x1bOC".to_vec()
                        } else {
                            b"\x1b[C".to_vec()
                        }),
                        "ArrowLeft" => Some(if app_cursor {
                            b"\x1bOD".to_vec()
                        } else {
                            b"\x1b[D".to_vec()
                        }),
                        "Home" => Some(if app_cursor {
                            b"\x1bOH".to_vec()
                        } else {
                            b"\x1b[H".to_vec()
                        }),
                        "End" => Some(if app_cursor {
                            b"\x1bOF".to_vec()
                        } else {
                            b"\x1b[F".to_vec()
                        }),
                        "PageUp" => Some(b"\x1b[5~".to_vec()),
                        "PageDown" => Some(b"\x1b[6~".to_vec()),
                        "Insert" => Some(b"\x1b[2~".to_vec()),
                        "Delete" => Some(b"\x1b[3~".to_vec()),
                        "F1" => Some(b"\x1bOP".to_vec()),
                        "F2" => Some(b"\x1bOQ".to_vec()),
                        "F3" => Some(b"\x1bOR".to_vec()),
                        "F4" => Some(b"\x1bOS".to_vec()),
                        "F5" => Some(b"\x1b[15~".to_vec()),
                        "F6" => Some(b"\x1b[17~".to_vec()),
                        "F7" => Some(b"\x1b[18~".to_vec()),
                        "F8" => Some(b"\x1b[19~".to_vec()),
                        "F9" => Some(b"\x1b[20~".to_vec()),
                        "F10" => Some(b"\x1b[21~".to_vec()),
                        "F11" => Some(b"\x1b[23~".to_vec()),
                        "F12" => Some(b"\x1b[24~".to_vec()),
                        "c" | "C" if modifiers.ctrl => Some(vec![0x03]),
                        "d" | "D" if modifiers.ctrl => Some(vec![0x04]),
                        "l" | "L" if modifiers.ctrl => Some(vec![0x0c]),
                        "z" | "Z" if modifiers.ctrl => Some(vec![0x1a]),
                        "a" | "A" if modifiers.ctrl => Some(vec![0x01]),
                        "e" | "E" if modifiers.ctrl => Some(vec![0x05]),
                        "k" | "K" if modifiers.ctrl => Some(vec![0x0b]),
                        "u" | "U" if modifiers.ctrl => Some(vec![0x15]),
                        "w" | "W" if modifiers.ctrl => Some(vec![0x17]),
                        "r" | "R" if modifiers.ctrl => Some(vec![0x12]),
                        k if k.len() == 1
                            && !modifiers.ctrl
                            && !modifiers.alt
                            && !modifiers.meta =>
                        {
                            Some(k.as_bytes().to_vec())
                        }
                        _ => None,
                    };
                    if let Some(bytes) = bytes {
                        #[cfg(not(target_arch = "wasm32"))]
                        if let Some(w) = sess.writer {
                            if let Ok(mut w) = w.lock() {
                                let _ = w.write_all(&bytes);
                                let _ = w.flush();
                            }
                        }
                    }
                }
            }),
        );

        // Paste -> PTY (bracketed paste when enabled)
        let state_id_p = self.state_id;
        renderer.register_handler(
            "paste",
            Arc::new(move |event| {
                if let cvkg_core::Event::Paste(text) = event {
                    if text.is_empty() {
                        return;
                    }
                    let sys = load_system_state();
                    let Some(sess) = sys
                        .get_component_state::<PtySession>(state_id_p)
                        .and_then(|a| a.read().ok().map(|g| g.clone()))
                    else {
                        return;
                    };
                    #[cfg(not(target_arch = "wasm32"))]
                    let bracketed = sess
                        .parser
                        .as_ref()
                        .and_then(|p| p.lock().ok().map(|p| p.screen().bracketed_paste()))
                        .unwrap_or(false);
                    #[cfg(target_arch = "wasm32")]
                    let bracketed = false;
                    #[cfg(not(target_arch = "wasm32"))]
                    if let Some(w) = sess.writer {
                        if let Ok(mut w) = w.lock() {
                            if bracketed {
                                let _ = w.write_all(b"\x1b[200~");
                                let _ = w.write_all(text.as_bytes());
                                let _ = w.write_all(b"\x1b[201~");
                            } else {
                                let _ = w.write_all(text.as_bytes());
                            }
                            let _ = w.flush();
                        }
                    }
                }
            }),
        );

        renderer.pop_vnode();
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn encode_mouse(
    enc: vt100::MouseProtocolEncoding,
    button: u8,
    col: i32,
    row: i32,
    release: bool,
) -> String {
    match enc {
        vt100::MouseProtocolEncoding::Sgr => format!(
            "\x1b[<{};{};{}{}",
            button,
            col,
            row,
            if release { 'm' } else { 'M' }
        ),
        _ => {
            let mut b = button + 32;
            if release {
                b = 3 + 32;
            }
            let c = (col.clamp(1, 223) as u8 + 32) as char;
            let r = (row.clamp(1, 223) as u8 + 32) as char;
            format!("\x1b[M{}{}{}", b as char, c, r)
        }
    }
}

fn handle_osc_queries(buf: &[u8], writer: &Arc<Mutex<Box<dyn Write + Send>>>) {
    let s = String::from_utf8_lossy(buf);
    let mut responses: Vec<Vec<u8>> = Vec::new();
    for (code, rgb) in [
        ("10", "rgb:cccc/cccc/cccc"),
        ("11", "rgb:0c0c/0f0f/1414"),
        ("12", "rgb:cccc/cccc/cccc"),
    ] {
        let q = format!("]{};?", code);
        if s.contains(&q) {
            responses.push(format!("\x1b]{};{}\x07", code, rgb).into_bytes());
        }
    }
    // OSC 52 query: ]52;c;?
    if s.contains("]52;c;?") || s.contains("]52;p;?") {
        #[cfg(not(target_arch = "wasm32"))]
        let clip = arboard::Clipboard::new()
            .and_then(|mut c| c.get_text())
            .unwrap_or_default();
        #[cfg(target_arch = "wasm32")]
        let clip = String::new();
        let b64 = base64_encode(clip.as_bytes());
        responses.push(format!("\x1b]52;c;{}\x07", b64).into_bytes());
    }
    // Primary DA query CSI c or CSI 0 c
    if s.contains("\x1b[c") || s.contains("\x1b[0c") {
        responses.push(b"\x1b[?62;1;2;6;9;15;22c".to_vec()); // VT220-ish with common caps
    }
    if !responses.is_empty() {
        if let Ok(mut w) = writer.lock() {
            for r in responses {
                let _ = w.write_all(&r);
            }
            let _ = w.flush();
        }
    }
}

fn base64_encode(input: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    let mut i = 0;
    while i < input.len() {
        let b0 = input[i] as u32;
        let b1 = if i + 1 < input.len() {
            input[i + 1] as u32
        } else {
            0
        };
        let b2 = if i + 2 < input.len() {
            input[i + 2] as u32
        } else {
            0
        };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(T[((n >> 18) & 63) as usize] as char);
        out.push(T[((n >> 12) & 63) as usize] as char);
        out.push(if i + 1 < input.len() {
            T[((n >> 6) & 63) as usize] as char
        } else {
            '='
        });
        out.push(if i + 2 < input.len() {
            T[(n & 63) as usize] as char
        } else {
            '='
        });
        i += 3;
    }
    out
}

#[derive(Clone, Debug)]
struct SixelImage {
    name: String,
    png: Vec<u8>,
    px_w: u32,
    px_h: u32,
}

fn decode_sixel(dcs: &[u8]) -> Option<SixelImage> {
    let s = String::from_utf8_lossy(dcs);
    let q = s.find('q')?;
    let data = &s[q + 1..];
    let mut colors: std::collections::HashMap<u16, [u8; 4]> = std::collections::HashMap::new();
    // basic VT340-like defaults
    let defaults = [
        [0, 0, 0],
        [51, 51, 204],
        [204, 51, 51],
        [51, 204, 51],
        [204, 51, 204],
        [51, 204, 204],
        [204, 204, 51],
        [204, 204, 204],
        [51, 51, 51],
        [102, 102, 255],
        [255, 102, 102],
        [102, 255, 102],
        [255, 102, 255],
        [102, 255, 255],
        [255, 255, 102],
        [255, 255, 255],
    ];
    for (i, c) in defaults.iter().enumerate() {
        colors.insert(i as u16, [c[0], c[1], c[2], 255]);
    }
    let mut cur_color: u16 = 0;
    let mut x: u32 = 0;
    let mut y_band: u32 = 0;
    let mut pixels: std::collections::HashMap<(u32, u32), [u8; 4]> =
        std::collections::HashMap::new();
    let mut max_x: u32 = 0;
    let mut max_y: u32 = 0;
    let mut raster_w: u32 = 0;
    let mut raster_h: u32 = 0;
    let chars: Vec<char> = data.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        match c {
            '"' => {
                // raster attributes: " Pan Pad Ph Pv
                i += 1;
                let mut nums: Vec<u32> = Vec::new();
                let mut n = String::new();
                while i < chars.len() {
                    let ch = chars[i];
                    if ch.is_ascii_digit() {
                        n.push(ch);
                        i += 1;
                        continue;
                    }
                    if ch == ';' {
                        nums.push(n.parse().unwrap_or(0));
                        n.clear();
                        i += 1;
                        continue;
                    }
                    break;
                }
                if !n.is_empty() {
                    nums.push(n.parse().unwrap_or(0));
                }
                if nums.len() >= 4 {
                    raster_w = nums[2];
                    raster_h = nums[3];
                }
            }
            '#' => {
                i += 1;
                let mut n = String::new();
                while i < chars.len() && chars[i].is_ascii_digit() {
                    n.push(chars[i]);
                    i += 1;
                }
                let idx: u16 = n.parse().unwrap_or(cur_color);
                if i < chars.len() && chars[i] == ';' {
                    i += 1;
                    let mut kind = String::new();
                    while i < chars.len() && chars[i].is_ascii_digit() {
                        kind.push(chars[i]);
                        i += 1;
                    }
                    if kind == "2" {
                        let mut parts = [0u8; 3];
                        for p in 0..3 {
                            if i < chars.len() && chars[i] == ';' {
                                i += 1;
                            }
                            let mut v = String::new();
                            while i < chars.len() && chars[i].is_ascii_digit() {
                                v.push(chars[i]);
                                i += 1;
                            }
                            let n: u32 = v.parse().unwrap_or(0);
                            parts[p] = ((n.min(100) * 255 / 100) as u8);
                        }
                        colors.insert(idx, [parts[0], parts[1], parts[2], 255]);
                    } else if kind == "1" {
                        // HLS: #idx;1;h;l;s
                        let mut vals = [0u32; 3];
                        for p in 0..3 {
                            if i < chars.len() && chars[i] == ';' {
                                i += 1;
                            }
                            let mut v = String::new();
                            while i < chars.len() && chars[i].is_ascii_digit() {
                                v.push(chars[i]);
                                i += 1;
                            }
                            vals[p] = v.parse().unwrap_or(0);
                        }
                        let (r, g, b) = hls_to_rgb(vals[0], vals[1], vals[2]);
                        colors.insert(idx, [r, g, b, 255]);
                    } else {
                        while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == ';') {
                            i += 1;
                        }
                    }
                }
                cur_color = idx;
            }
            '!' => {
                i += 1;
                let mut n = String::new();
                while i < chars.len() && chars[i].is_ascii_digit() {
                    n.push(chars[i]);
                    i += 1;
                }
                let count: u32 = n.parse().unwrap_or(1);
                if i < chars.len() {
                    let ch = chars[i];
                    i += 1;
                    if ('?'..='~').contains(&ch) {
                        let bits = (ch as u8) - 0x3F;
                        let col = *colors.get(&cur_color).unwrap_or(&[255, 255, 255, 255]);
                        for dx in 0..count {
                            for bit in 0..6u32 {
                                if (bits & (1 << bit)) != 0 {
                                    let py = y_band * 6 + bit;
                                    pixels.insert((x + dx, py), col);
                                    if py + 1 > max_y {
                                        max_y = py + 1;
                                    }
                                }
                            }
                        }
                        x += count;
                        if x > max_x {
                            max_x = x;
                        }
                    }
                }
            }
            '$' => {
                x = 0;
                i += 1;
            }
            '-' => {
                x = 0;
                y_band += 1;
                i += 1;
            }
            c if ('?'..='~').contains(&c) => {
                let bits = (c as u8) - 0x3F;
                let col = *colors.get(&cur_color).unwrap_or(&[255, 255, 255, 255]);
                for bit in 0..6u32 {
                    if (bits & (1 << bit)) != 0 {
                        let py = y_band * 6 + bit;
                        pixels.insert((x, py), col);
                        if py + 1 > max_y {
                            max_y = py + 1;
                        }
                    }
                }
                x += 1;
                if x > max_x {
                    max_x = x;
                }
                i += 1;
            }
            _ => {
                i += 1;
            }
        }
    }
    if raster_w > 0 {
        max_x = max_x.max(raster_w);
    }
    if raster_h > 0 {
        max_y = max_y.max(raster_h);
    }
    if max_x == 0 || max_y == 0 {
        return None;
    }
    let mut rgba = vec![0u8; (max_x * max_y * 4) as usize];
    for ((px, py), col) in pixels.iter() {
        if *px < max_x && *py < max_y {
            let idx = ((py * max_x + px) * 4) as usize;
            rgba[idx..idx + 4].copy_from_slice(col);
        }
    }
    let mut png = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut png, max_x, max_y);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().ok()?;
        writer.write_image_data(&rgba).ok()?;
    }
    Some(SixelImage {
        name: format!("sixel_{}_{}", max_x, max_y),
        png,
        px_w: max_x,
        px_h: max_y,
    })
}

fn hls_to_rgb(h: u32, l: u32, s: u32) -> (u8, u8, u8) {
    // h:0-360, l/s:0-100
    let l = (l.min(100) as f32) / 100.0;
    let s = (s.min(100) as f32) / 100.0;
    let h = (h % 360) as f32 / 360.0;
    if s == 0.0 {
        let v = (l * 255.0) as u8;
        return (v, v, v);
    }
    let q = if l < 0.5 {
        l * (1.0 + s)
    } else {
        l + s - l * s
    };
    let p = 2.0 * l - q;
    fn hue(p: f32, q: f32, mut t: f32) -> f32 {
        if t < 0.0 {
            t += 1.0;
        }
        if t > 1.0 {
            t -= 1.0;
        }
        if t < 1.0 / 6.0 {
            return p + (q - p) * 6.0 * t;
        }
        if t < 1.0 / 2.0 {
            return q;
        }
        if t < 2.0 / 3.0 {
            return p + (q - p) * (2.0 / 3.0 - t) * 6.0;
        }
        p
    }
    let r = (hue(p, q, h + 1.0 / 3.0) * 255.0) as u8;
    let g = (hue(p, q, h) * 255.0) as u8;
    let b = (hue(p, q, h - 1.0 / 3.0) * 255.0) as u8;
    (r, g, b)
}

fn handle_csi_queries(
    buf: &[u8],
    writer: &Arc<Mutex<Box<dyn Write + Send>>>,
    parser: &Arc<Mutex<vt100::Parser>>,
) {
    let s = String::from_utf8_lossy(buf);
    let mut responses: Vec<Vec<u8>> = Vec::new();
    if s.contains("\x1b[5n") {
        responses.push(b"\x1b[0n".to_vec());
    } // device status OK
    if s.contains("\x1b[6n") {
        if let Ok(p) = parser.lock() {
            let (r, c) = p.screen().cursor_position();
            responses.push(format!("\x1b[{};{}R", r + 1, c + 1).into_bytes());
        }
    }
    if s.contains("\x1b[?6n") {
        // DECXCPR
        if let Ok(p) = parser.lock() {
            let (r, c) = p.screen().cursor_position();
            responses.push(format!("\x1b[?{};{};1R", r + 1, c + 1).into_bytes());
        }
    }
    if s.contains("\x1b[>c") || s.contains("\x1b[>0c") {
        // secondary DA
        responses.push(b"\x1b[>41;0;0c".to_vec());
    }
    if s.contains("\x1b[14t") {
        responses.push(b"\x1b[4;480;800t".to_vec());
    } // pixel size (approx)
    if s.contains("\x1b[18t") {
        // text area size
        if let Ok(p) = parser.lock() {
            let (r, c) = p.screen().size();
            responses.push(format!("\x1b[8;{};{}t", r, c).into_bytes());
        }
    }
    if !responses.is_empty() {
        if let Ok(mut w) = writer.lock() {
            for r in responses {
                let _ = w.write_all(&r);
            }
            let _ = w.flush();
        }
    }
}

fn handle_osc52(buf: &[u8]) {
    // Minimal OSC 52 handler: ESC ] 52 ; c ; <data> BEL or ST
    let s = String::from_utf8_lossy(buf);
    if let Some(pos) = s.find("]52;") {
        let rest = &s[pos + 4..];
        // take until BEL or ESC\
        let end = rest
            .find('\u{7}')
            .or_else(|| rest.find("\x1b\\"))
            .unwrap_or(rest.len());
        let payload = &rest[..end];
        let data = payload.split(';').last().unwrap_or("").trim();
        if data.is_empty() || data == "?" {
            return;
        }
        if let Some(bytes) = base64_decode(data) {
            if let Ok(text) = String::from_utf8(bytes) {
                #[cfg(not(target_arch = "wasm32"))]
                if let Ok(mut cb) = arboard::Clipboard::new() {
                    let _ = cb.set_text(text);
                }
            }
        }
    }
}

fn base64_decode(input: &str) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let mut val: u32 = 0;
    let mut valb: i32 = -8;
    for c in input.bytes() {
        let d = match c {
            b'A'..=b'Z' => (c - b'A') as i32,
            b'a'..=b'z' => (c - b'a' + 26) as i32,
            b'0'..=b'9' => (c - b'0' + 52) as i32,
            b'+' => 62,
            b'/' => 63,
            b'=' => {
                break;
            }
            b'\n' | b'\r' | b' ' => continue,
            _ => return None,
        };
        val = (val << 6) | d as u32;
        valb += 6;
        if valb >= 0 {
            out.push(((val >> valb) & 0xFF) as u8);
            valb -= 8;
        }
    }
    Some(out)
}

fn extract_and_decode_sixel(buf: &[u8]) -> (Vec<u8>, bool, Vec<SixelImage>) {
    let mut out = Vec::with_capacity(buf.len());
    let mut i = 0;
    let mut had = false;
    let mut images = Vec::new();
    while i < buf.len() {
        if i + 1 < buf.len() && buf[i] == 0x1b && buf[i + 1] == b'P' {
            had = true;
            let start = i + 2;
            i += 2;
            let mut end = i;
            while i < buf.len() {
                if buf[i] == 0x07 {
                    end = i;
                    i += 1;
                    break;
                }
                if i + 1 < buf.len() && buf[i] == 0x1b && buf[i + 1] == b'\\' {
                    end = i;
                    i += 2;
                    break;
                }
                i += 1;
            }
            if end > start {
                let payload = &buf[start..end];
                if let Some(img) = decode_sixel(payload) {
                    images.push(img);
                }
            }
            continue;
        }
        out.push(buf[i]);
        i += 1;
    }
    (out, had, images)
}

fn strip_dcs_sequences(buf: &[u8]) -> (Vec<u8>, bool) {
    // Strip DCS sequences: ESC P ... (BEL or ESC \)
    let mut out = Vec::with_capacity(buf.len());
    let mut i = 0;
    let mut had = false;
    while i < buf.len() {
        if i + 1 < buf.len() && buf[i] == 0x1b && buf[i + 1] == b'P' {
            had = true;
            i += 2;
            while i < buf.len() {
                if buf[i] == 0x07 {
                    i += 1;
                    break;
                }
                if i + 1 < buf.len() && buf[i] == 0x1b && buf[i + 1] == b'\\' {
                    i += 2;
                    break;
                }
                i += 1;
            }
            continue;
        }
        out.push(buf[i]);
        i += 1;
    }
    (out, had)
}
fn selected_text(
    sel: &TermSelection,
    history_lines: &[String],
    visible_lines: &[String],
) -> String {
    let (Some((sr, sc)), Some((er, ec))) = (sel.start, sel.end) else {
        return String::new();
    };
    let (a_r, a_c, b_r, b_c) = if (sr, sc as i32) <= (er, ec as i32) {
        (sr, sc as i32, er, ec as i32)
    } else {
        (er, ec as i32, sr, sc as i32)
    };
    let mut out = String::new();
    for abs in a_r..=b_r {
        let line = if abs < 0 {
            String::new()
        } else if (abs as usize) < history_lines.len() {
            history_lines[abs as usize].clone()
        } else {
            let vi = (abs as usize).saturating_sub(history_lines.len());
            visible_lines.get(vi).cloned().unwrap_or_default()
        };
        let chars: Vec<char> = line.chars().collect();
        let start_col = if abs == a_r {
            a_c.max(0) as usize
        } else {
            0usize
        };
        let end_col = if abs == b_r {
            b_c.max(0) as usize
        } else {
            chars.len().saturating_sub(1)
        };
        let sidx = start_col.min(chars.len());
        let eidx = (end_col + 1).min(chars.len());
        if sidx < eidx {
            out.extend(chars[sidx..eidx].iter());
        }
        if abs != b_r {
            out.push('\n');
        }
    }
    out.trim_end().to_string()
}

fn rewrap_history_with_map(lines: &[String], new_cols: u16) -> (Vec<String>, Vec<i32>) {
    // Conservative rewrap: split overlong rows to new width; keep short rows as logical lines.
    // Returns (new_lines, old_index_to_new_index_map).
    let new_cols_usize = (new_cols as usize).max(1);
    let mut out: Vec<String> = Vec::new();
    let mut map: Vec<i32> = Vec::with_capacity(lines.len());
    for line in lines.iter() {
        map.push(out.len() as i32);
        let chars: Vec<char> = line.chars().collect();
        if chars.len() <= new_cols_usize {
            out.push(line.clone());
        } else {
            // split overlong lines into wrapped segments
            let mut i = 0usize;
            while i < chars.len() {
                let end = (i + new_cols_usize).min(chars.len());
                out.push(chars[i..end].iter().collect());
                i = end;
            }
            if chars.is_empty() {
                out.push(String::new());
            }
        }
    }
    if out.is_empty() {
        out.push(String::new());
        map.clear();
        map.push(0);
    }
    (out, map)
}
fn selection_contains(sel: &TermSelection, abs_line: i32, col: u16) -> bool {
    let (Some((sr, sc)), Some((er, ec))) = (sel.start, sel.end) else {
        return false;
    };
    let (a_r, a_c, b_r, b_c) = if (sr, sc as i32) <= (er, ec as i32) {
        (sr, sc as i32, er, ec as i32)
    } else {
        (er, ec as i32, sr, sc as i32)
    };
    let col = col as i32;
    if abs_line < a_r || abs_line > b_r {
        return false;
    }
    if a_r == b_r {
        return col >= a_c && col <= b_c;
    }
    if abs_line == a_r {
        return col >= a_c;
    }
    if abs_line == b_r {
        return col <= b_c;
    }
    true
}
