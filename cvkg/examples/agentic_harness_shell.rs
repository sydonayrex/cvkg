use cvkg::components::PtyTerminal;
use cvkg::components::agent_chat::AgentChat;
use cvkg::components::command_palette::MimirSpotlight;
use cvkg::components::file_tree::{FileItem, FileKind, YggdrasilTree};
use cvkg::components::text_editor::TextEditor;
use cvkg::core::{Rect, Renderer, load_system_state, update_system_state};
use cvkg::prelude::*;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::Duration;

#[derive(Clone, Default)]
struct HarnessState {
    chat_input: String,
    messages: Vec<(String, String)>,
    selected_file: String,
    editor_text: String,
    status: String,
    model_index: usize,
    streaming: bool,
    focus_id: String,
    focus_stack: Vec<String>,
}

fn state_id() -> u64 {
    0xA6E7_0001
}

fn default_state() -> HarnessState {
    HarnessState {
        chat_input: String::new(),
        messages: vec![(
            "assistant".into(),
            "Harness shell ready. Select a file, type in chat, or type to filter commands.".into(),
        )],
        selected_file: "main.rs".into(),
        editor_text: "fn main() {\n    println!(\"hello harness\");\n}\n".into(),
        status: "Ready".into(),
        model_index: 0,
        streaming: false,
        focus_id: "editor".into(),
        focus_stack: vec![],
    }
}

fn get_state() -> HarnessState {
    load_system_state()
        .get_component_state::<HarnessState>(state_id())
        .and_then(|a| a.read().ok().map(|g| g.clone()))
        .unwrap_or_else(default_state)
}

fn set_state(f: impl FnOnce(&mut HarnessState)) {
    update_system_state(|s| {
        let mut ns = s.clone();
        let mut st = ns
            .get_component_state::<HarnessState>(state_id())
            .and_then(|a| a.read().ok().map(|g| g.clone()))
            .unwrap_or_else(default_state);
        f(&mut st);
        ns.set_component_state(state_id(), st);
        ns
    });
}

fn push_focus(id: &str) {
    let id = id.to_string();
    set_state(|st| {
        if st.focus_id != id {
            st.focus_stack.push(st.focus_id.clone());
            st.focus_id = id;
        }
    });
}
fn restore_focus() {
    set_state(|st| {
        if let Some(prev) = st.focus_stack.pop() {
            st.focus_id = prev;
        }
    });
}

fn append_assistant_chunk(chunk: &str) {
    let chunk = chunk.to_string();
    set_state(move |st| {
        st.streaming = true;
        if let Some((role, last)) = st.messages.last_mut() {
            if role == "assistant_stream" {
                last.push_str(&chunk);
                return;
            }
        }
        st.messages.push(("assistant_stream".into(), chunk));
    });
}
fn finalize_stream(status: &str) {
    let status = status.to_string();
    set_state(move |st| {
        st.streaming = false;
        if let Some((role, _)) = st.messages.last_mut() {
            if role == "assistant_stream" {
                *role = "assistant".into();
            }
        }
        st.status = status;
    });
}

/// Real backend protocol: SSE over HTTP/1.1 (fallback to local mock chunks if no server).
fn stream_backend_response(prompt: String, file: String) {
    std::thread::spawn(move || {
        // Try real SSE endpoint: http://127.0.0.1:11434/api/generate or /v1/chat/completions style local server.
        // Protocol: HTTP/1.1 GET/POST with `Accept: text/event-stream`, parse `data:` lines.
        let addr =
            std::env::var("CVKG_AGENT_SSE_ADDR").unwrap_or_else(|_| "127.0.0.1:11434".into());
        let path = std::env::var("CVKG_AGENT_SSE_PATH").unwrap_or_else(|_| "/v1/stream".into());
        let body = format!(
            "{{\"prompt\":{},\"file\":{}}}",
            serde_json_like(&prompt),
            serde_json_like(&file)
        );
        let req = format!(
            "POST {} HTTP/1.1\r\nHost: {}\r\nContent-Type: application/json\r\nAccept: text/event-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            path,
            addr,
            body.len(),
            body
        );
        if let Ok(mut stream) = TcpStream::connect(&addr) {
            let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
            let _ = stream.write_all(req.as_bytes());
            let mut buf = [0u8; 1024];
            let mut pending = String::new();
            let mut saw_data = false;
            loop {
                match stream.read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) => {
                        pending.push_str(&String::from_utf8_lossy(&buf[..n]));
                        while let Some(pos) = pending.find('\n') {
                            let mut line = pending[..pos].to_string();
                            pending = pending[pos + 1..].to_string();
                            if line.ends_with('\r') {
                                line.pop();
                            }
                            if let Some(data) = line.strip_prefix("data:") {
                                let data = data.trim();
                                if data == "[DONE]" {
                                    finalize_stream("Agent responded (SSE complete)");
                                    return;
                                }
                                if !data.is_empty() {
                                    saw_data = true;
                                    append_assistant_chunk(data);
                                    append_assistant_chunk(" ");
                                }
                            }
                        }
                    }
                    Err(_) => break,
                }
            }
            if saw_data {
                finalize_stream("Agent responded (SSE complete)");
                return;
            }
        }
        // Fallback mock stream (local protocol simulation) when no backend is reachable.
        for chunk in [
            "(local mock stream) ",
            "Thinking about ",
            &prompt,
            " ... ",
            "file=",
            &file,
        ] {
            std::thread::sleep(Duration::from_millis(100));
            append_assistant_chunk(chunk);
        }
        finalize_stream("Agent responded (mock stream complete)");
    });
}

fn serde_json_like(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            _ => out.push(c),
        }
    }
    out.push('"');
    out
}

#[derive(Clone, Default)]
struct HarnessApp;

impl View for HarnessApp {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }
    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "HarnessApp");
        renderer.fill_rect(rect, [0.07, 0.08, 0.10, 1.0]);
        let st = get_state();

        let header = Rect {
            x: rect.x,
            y: rect.y,
            width: rect.width,
            height: 32.0,
        };
        renderer.draw_text_raw(
            "CVKG Agentic Harness Shell (mock)",
            header.x + 12.0,
            header.y + 20.0,
            14.0,
            [0.92, 0.94, 0.98, 1.0],
        );
        renderer.draw_text_raw(
            &format!(
                "Status: {} | File: {} | Focus: {}",
                st.status, st.selected_file, st.focus_id
            ),
            header.x + 320.0,
            header.y + 20.0,
            12.0,
            [0.65, 0.70, 0.78, 1.0],
        );

        let left = Rect {
            x: rect.x + 8.0,
            y: rect.y + 40.0,
            width: 260.0,
            height: rect.height - 48.0,
        };
        let mid = Rect {
            x: left.x + left.width + 8.0,
            y: rect.y + 40.0,
            width: (rect.width - 292.0) * 0.55,
            height: rect.height - 48.0,
        };
        let right = Rect {
            x: mid.x + mid.width + 8.0,
            y: rect.y + 40.0,
            width: rect.width - (mid.x + mid.width - rect.x) - 16.0,
            height: rect.height - 48.0,
        };
        let editor_rect = Rect {
            x: mid.x,
            y: mid.y,
            width: mid.width,
            height: mid.height * 0.62,
        };
        let term_rect = Rect {
            x: mid.x,
            y: mid.y + editor_rect.height + 8.0,
            width: mid.width,
            height: mid.height - editor_rect.height - 8.0,
        };

        let tree = YggdrasilTree::new(
            vec![FileItem {
                id: "src".into(),
                name: "src".into(),
                kind: FileKind::Folder,
                is_expanded: true,
                is_selected: false,
                children: Some(vec![
                    FileItem {
                        id: "main.rs".into(),
                        name: "main.rs".into(),
                        kind: FileKind::Text,
                        is_expanded: false,
                        is_selected: st.selected_file == "main.rs",
                        children: None,
                    },
                    FileItem {
                        id: "lib.rs".into(),
                        name: "lib.rs".into(),
                        kind: FileKind::Text,
                        is_expanded: false,
                        is_selected: st.selected_file == "lib.rs",
                        children: None,
                    },
                ]),
            }],
            |id| {
                let id = id.to_string();
                set_state(move |st| {
                    st.selected_file = id.clone();
                    st.focus_id = "editor".into();
                    st.status = format!("Selected {}", id);
                    st.editor_text = match id.as_str() {
                        "main.rs" => "fn main() {\n    println!(\"hello harness\");\n}\n".into(),
                        "lib.rs" => {
                            "pub fn hello() -> &'static str {\n    \"hello from lib\"\n}\n".into()
                        }
                        _ => st.editor_text.clone(),
                    };
                    st.messages
                        .push(("assistant".into(), format!("Opened {} (mock).", id)));
                });
            },
            |_id| {},
        );
        tree.render(renderer, left);

        let mut editor = TextEditor::new(|s| {
            set_state(|st| st.editor_text = s);
        });
        editor.text = st.editor_text.clone();
        editor.placeholder = "Code / prompt buffer...".into();
        editor.is_focused = st.focus_id == "editor";
        editor.render(renderer, editor_rect);

        let term = PtyTerminal::new(0xA6E7_7E4A_0001)
            .title("PTY Terminal (real shell)")
            .focused(st.focus_id == "terminal");
        term.render(renderer, term_rect);
        renderer.register_handler(
            "pointerdown",
            std::sync::Arc::new(move |event| {
                if let cvkg_core::Event::PointerDown { x, y, .. } = event {
                    if term_rect.contains(x, y) {
                        set_state(|st| st.focus_id = "terminal".into());
                    }
                }
            }),
        );

        let mut chat = AgentChat::new()
            .input(&st.chat_input)
            .model(st.model_index)
            .suggestions(vec![
                "Summarize file".into(),
                "Explain error".into(),
                "Refactor".into(),
            ]);
        for (role, msg) in &st.messages {
            let role = if role == "assistant_stream" {
                "assistant"
            } else {
                role.as_str()
            };
            chat = chat.message(role, msg);
        }
        let chat = chat
            .streaming(st.streaming)
            .on_input_change(|s| {
                set_state(|st| {
                    st.chat_input = s;
                    st.focus_id = "chat".into();
                })
            })
            .on_submit(|s| {
                set_state(|st| {
                    let prompt = s.trim().to_string();
                    if prompt.is_empty() || st.streaming {
                        return;
                    }
                    st.messages.push(("user".into(), prompt.clone()));
                    st.chat_input.clear();
                    st.status = "Streaming...".into();
                    st.focus_id = "chat".into();
                    let file = st.selected_file.clone();
                    stream_backend_response(prompt, file);
                })
            })
            .on_stop(|| {
                set_state(|st| {
                    st.streaming = false;
                    st.status = "Stopped (mock)".into();
                })
            })
            .on_suggestion(|_i, s| {
                set_state(|st| {
                    st.chat_input = s;
                    st.focus_id = "chat".into();
                })
            })
            .on_model_select(|idx| {
                set_state(|st| {
                    st.model_index = idx;
                    st.status = format!("Model {}", idx);
                })
            });
        chat.render(renderer, right);

        let palette = MimirSpotlight::new()
            .command("Open main.rs", Some("Enter"), || {
                push_focus("palette");
                set_state(|st| {
                    st.selected_file = "main.rs".into();
                    st.editor_text = "fn main() {\n    println!(\"hello harness\");\n}\n".into();
                    st.status = "Command: Open main.rs".into();
                });
                restore_focus();
            })
            .command("Run Agent", Some("Cmd+Enter"), || {
                push_focus("palette");
                set_state(|st| {
                    st.messages
                        .push(("assistant".into(), "(mock) agent run complete.".into()));
                    st.status = "Command: Run Agent".into();
                });
                restore_focus();
            })
            .command("Clear Chat", None, || {
                push_focus("palette");
                set_state(|st| {
                    st.messages.clear();
                    st.status = "Chat cleared".into();
                });
                restore_focus();
            })
            .open();
        palette.render(renderer, rect);
        renderer.pop_vnode();
    }
}

fn main() {
    cvkg::native::NativeRenderer::run(HarnessApp::default(), None);
}
